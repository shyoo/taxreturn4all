# California Form 540 Core Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `f540` (core return and `schca`; `StateSummaryConfig` keys: `ca.summary.total_tax`, `ca.summary.refund_or_owed`, `ca.summary.agi`; primary form ID `ca.f540`, `schca`) |
| Sources | **2026 Primary:** `ftb.taxnews-2026-10.2026`, `ftb.i540es.2026`, `ftb.f540es.2026`<br>**Structural / Unchanged-Baseline Forms (2025 FTB forms/booklets pending late-December 2026 FTB 540 Booklet & blank PDFs):** `ftb.p540.2025`, `ftb.blank.f540.2025`, `ftb.blank.schca.2025`, `ftb.p1001.2025`<br>**Federal Cross-References:** `research/specs/2026/us/f1040-core.md`, `congress.pl119-21.2025` |
| Author | Antigravity (Subagent), 2026-11-23 |
| Verifier | verified (independent review, 2026-11-23) |
| Scope | Full-year California resident Form 540 monetary core and Schedule CA (540) nonconformity/indexing for TY2026 (`ca.residency = "full_year_resident"`), consuming federal AGI (`us.f1040.l11b`). Explicitly `Unsupported` boundaries listed below. Identity, bank details, and signature fields are outside computation. |

---

## Release & Pre-Filing Readiness Note (Tax Year 2026)

1. **Primary TY2026 Authority Coverage:** All TY2026 California dollar amounts, indexed Tax Rate Schedules (`X`, `Y`, `Z`), standard deductions, exemption credits, Renter's Credit AGI caps, Behavioral Health Services Tax formula, and SB 711 / SB 1435 conformity rules in this specification are extracted directly from cached TY2026 FTB primary documents (`ftb.taxnews-2026-10.2026`, `ftb.i540es.2026`, `ftb.f540es.2026`).
2. **Pre-Release FTB Booklet Handling (Late December 2026):** `ftb.taxnews-2026-10.2026` explicitly notes: *"The complete 2026 tax rates and exemption amounts will be available on FTB's website in late December."* Because the final 2026 `Form 540 Booklet`, printed Tax Table, Form FTB 3514 Booklet, and blank fillable PDFs are not yet published:
   - **Taxable Income `<= $100,000` (`ca.f540.l31`):** Computed directly from the exact published **2026 Tax Rate Schedules X, Y, Z** (`ftb.taxnews-2026-10.2026`), and the engine emits a **non-blocking `Info` diagnostic** whenever `$0 < ca.f540.l19 <= $100,000` (noting that the printed 2026 FTB Tax Table `$100`-band midpoints, expected late December 2026, may differ by a few dollars).
   - **Unpublished 2026 Indexed Thresholds (`Unsupported` above TY2025 floor):** `ftb.taxnews-2026-10.2026` does not yet publish the 2026 CCPI-indexed AGI phaseout thresholds for Exemption Credits (Line 32) or the Itemized Deduction Limitation (Schedule CA Part II Line 29), nor the 2026 dependent standard deduction minimum/add-on (`ca.f540.l6`), nor 2026 CalEITC/YCTC/FYTC tables (Form FTB 3514). Rather than guessing or extrapolating `+3.4%` CCPI figures, the engine enforces explicit `Unsupported` boundaries whenever those unpublished 2026 thresholds are reached.
   - **Paper PDF Export:** Gated off (`Unsupported` for CA PDF generation) until final 2026 FTB blank PDFs ship.
3. **Whole-Dollar Arithmetic & Exact Money:** All computations use `t4a_money::Money` / `Rate` / exact `Decimal` (`clippy::float_arithmetic` denied). Form line amounts round to the nearest whole dollar (`ROUND_HALF_UP`, `$0.50` rounds up), while rate schedule base taxes are preserved to exact cents before final whole-dollar rounding of `ca.f540.l31` (`ftb.taxnews-2026-10.2026`; `t4a-ca-2025` convention).

---

## Inputs

All facts are evaluated as of `tax_year = 2026` (`year_end = 2026-12-31`):

### Residency, Filing Status & Personal/Dependent Facts
- `ca.residency` (or `ca.residency.status`): `"full_year_resident"` (or `"full_year"`). `"part_year_resident"` / `"nonresident"` triggers `Unsupported` (Form 540NR).
- `ca.filing_status` (defaults to `us.filing_status`): `"single" | "mfj" | "mfs" | "hoh" | "qss"`. Mismatch `ca.filing_status != us.filing_status` emits `Unsupported` (pro-forma federal return required).
- `ca.is_registered_domestic_partner`: Boolean (`true` -> `Unsupported`, FTB Pub 737 pro-forma return).
- `ca.taxpayer.can_be_claimed_as_dependent`, `ca.spouse.can_be_claimed_as_dependent` (defaults to `us.{person}.can_be_claimed_as_dependent`): Booleans (`ca.f540.l6`).
- `ca.taxpayer.is_blind`, `ca.spouse.is_blind` (defaults to `us.{person}.is_blind`): Booleans (`ca.f540.l8`).
- `ca.taxpayer.is_senior`, `ca.spouse.is_senior` (defaults to `us.{person}.is_senior` or `dob <= 1962-01-01` [i.e., `dob < 1962-01-02`] for age 65+ in TY2026): Booleans (`ca.f540.l9`).
- `ca.dependents.count` (defaults to `us.dependents.count`): Integer (`ca.f540.l10`).
- `ca.spouse.itemizes`: Boolean (if `mfs` and spouse itemizes, standard deduction is `$0`).
- `ca.health_coverage.full_year`: Boolean (mandatory `true` confirmation; `false`/absent emits `Unsupported` FTB 3853).

### Federal Facts & Source Documents Consumed
- `us.f1040.l11b`: Federal AGI (`-> ca.f540.l13`).
- `us.f1040.{l1a..l7a}`, `us.f1040.{l2a..l6a}`, `us.sch1.{l1..l25}`: Schedule CA (540) Column A transfers.
- `us.f1040.itemizes`: Boolean (`true` -> `Unsupported` in `f540-core` pending 2026 Schedule CA Part II adaptation for TY2026 federal Schedule A line shifts in [`phase2-forms.md`](../us/phase2-forms.md) and 2026 FTB itemized deduction phaseout thresholds; CA-only itemizing uses `ca.itemized.*` when `us.f1040.itemizes == false`).
- `us.f1040.charity_non_itemizer` (`§ 170(p)`), `us.sch1a.{l13,l21,l30,l37,l38}` (Schedule 1-A), `us.f1040.l13a` (`§ 199A` QBID): **Consumed only to verify nonconformity** — these federal deductions occur below federal AGI (`us.f1040.l11b`) and never reduce `ca.f540.l13` or `ca.f540.l19`.
- **State Wages & Withholding (`us.w2.*`, `us.w2g.*`, `us.1099-*`):**
  - `ca.f540.l12 = sum(us.w2.*.box16)` (state wages).
  - `ca.f540.l71`: Sums California income tax withheld (`"CA"`, case-insensitive) across `us.w2.*.box17` (`box15 == "CA"`), `us.w2g.*.box15` (`box13 == "CA"`), `us.1099-r.*.box14` (`box15 == "CA"`), `us.1099-int.*.box17` (`box15 == "CA"`), `us.1099-div.*.box16` (`box14 == "CA"`), `us.1099-misc.*.box16` (`box17 == "CA"`), `us.1099-nec.*.box5` (`box6 == "CA"`), `us.1099-oid.*.box14` (`box12 == "CA"`), `us.1099-k.*.box8` (`box6 == "CA"`), plus `ca.1099.*.ca_withheld`. Non-zero state withholding lacking a state postal code emits `Unsupported`; non-CA state codes are ignored.
  - `us.w2.*.box12{a..d}` where `code == "W"`: Employer HSA contributions (`-> ca.schca.l1h.c`).
  - `us.1099-int.*.box3`: U.S. Treasury / Savings Bond interest (`-> ca.schca.l2b.b`).

### California Adjustment, Credit & Payment Inputs
- `ca.interest.us_obligations_excluded_from_box3`, `ca.interest.other_state_municipal`: Money.
- `ca.hsa.interest`, `ca.hsa.dividends`, `ca.hsa.medical_expenses`: Money; `ca.hsa.capital_gain`, `ca.hsa.archer_msa_rollover` (trigger `Unsupported`).
- `ca.alimony.received_post2018_pre2026`, `ca.alimony.paid_post2018_pre2026`: Money.
- `ca.itemized.*`: `medical_expenses`, `property_taxes`, `foreign_property_taxes`, `mortgage_interest`, `mortgage_eligibility_confirmed`, `investment_interest`, `charity.*`, `employee_expenses`, `tax_preparation_fees`, `investment_fees`, `gambling_losses` (for CA-only itemizing when `us.f1040.itemizes == false`).
- `ca.renters.*`: `paid_rent_half_year`, `lived_with_claiming_person`, `property_tax_exempt`, `claimed_homeowners_exemption`, `spouse_claimed_homeowners_exemption`, `spouses_lived_apart_all_year`, `mfs_lived_together`, `mfs_claim_full`, `mfs_spouse_qualifies`, `mfs_spouse_claims_zero`.
- `ca.use_tax.method`: `"none" | "worksheet" | "lookup_table"` (`"lookup_table"` emits `Unsupported` pending 2026 FTB table; `"worksheet"` uses `ca.use_tax.purchases_1000_or_more`, `local_rate`, `other_state_tax_paid`).
- `ca.estimated_payments_made`, `ca.withholding_592b_593`, `ca.refund.apply_to_estimated_tax`, `ca.contributions.*`.

---

## Lines

### 1. TY2026 California Indexed Parameters & Rate Schedules

#### 1A. Standard Deduction (`ftb.taxnews-2026-10.2026`, "2026 Indexing")
- **Single or Married/RDP filing separately (`single`, `mfs`):** **`$5,900`** (2025: `$5,706`; +3.4% CCPI).
- **Married/RDP filing jointly, Head of household, or Qualifying surviving spouse/RDP (`mfj`, `hoh`, `qss`):** **`$11,800`** (2025: `$11,412`).
- **MFS where spouse itemizes (`ca.spouse.itemizes == true`):** **`$0`**.
- **Dependent Standard Deduction (`ca.f540.l6 == true`):** **`Unsupported`** — `ftb.taxnews-2026-10.2026` does not publish the 2026 dependent standard deduction minimum or earned-income add-on (expected late December 2026).

#### 1B. Tax Rate Schedules X, Y, and Z (`ftb.taxnews-2026-10.2026`, "2026 California tax rate schedules")
Used for all `ca.f540.l19 > $0` (with non-blocking `Info` note when `0 < l19 <= $100,000` pending the printed 2026 FTB Tax Table). Formula: `Tax = round(base + rate * (l19 - over))`. Base taxes below match the printed FTB schedules and are verified continuous to the nearest cent across all brackets:

**Schedule X — Single or Married/RDP Filing Separately (`single`, `mfs`):**
| Over (`over`) | But Not Over | Printed Base Tax (`base`) | Marginal Rate (`rate`) |
| :--- | :--- | :--- | :--- |
| `$0` | `$11,456` | `$0.00` | `1.00%` |
| `$11,456` | `$27,157` | `$114.56` | `2.00%` |
| `$27,157` | `$42,861` | `$428.58` | `4.00%` |
| `$42,861` | `$59,498` | `$1,056.74` | `6.00%` |
| `$59,498` | `$75,197` | `$2,054.96` | `8.00%` |
| `$75,197` | `$384,109` | `$3,310.88` | `9.30%` |
| `$384,109` | `$460,927` | `$32,039.70` | `10.30%` |
| `$460,927` | `$768,213` | `$39,951.95` | `11.30%` |
| `$768,213` | `& OVER` | `$74,675.27` | `12.30%` |

**Schedule Y — Married/RDP Filing Jointly or Qualifying Surviving Spouse/RDP (`mfj`, `qss`):**
| Over (`over`) | But Not Over | Printed Base Tax (`base`) | Marginal Rate (`rate`) |
| :--- | :--- | :--- | :--- |
| `$0` | `$22,912` | `$0.00` | `1.00%` |
| `$22,912` | `$54,314` | `$229.12` | `2.00%` |
| `$54,314` | `$85,722` | `$857.16` | `4.00%` |
| `$85,722` | `$118,996` | `$2,113.48` | `6.00%` |
| `$118,996` | `$150,394` | `$4,109.92` | `8.00%` |
| `$150,394` | `$768,218` | `$6,621.76` | `9.30%` |
| `$768,218` | `$921,854` | `$64,079.39` | `10.30%` |
| `$921,854` | `$1,536,426` | `$79,903.90` | `11.30%` |
| `$1,536,426` | `& OVER` | `$149,350.54` | `12.30%` |

**Schedule Z — Head of Household (`hoh`):**
| Over (`over`) | But Not Over | Printed Base Tax (`base`) | Marginal Rate (`rate`) |
| :--- | :--- | :--- | :--- |
| `$0` | `$22,927` | `$0.00` | `1.00%` |
| `$22,927` | `$54,316` | `$229.27` | `2.00%` |
| `$54,316` | `$70,018` | `$857.05` | `4.00%` |
| `$70,018` | `$86,654` | `$1,485.13` | `6.00%` |
| `$86,654` | `$102,356` | `$2,483.29` | `8.00%` |
| `$102,356` | `$522,385` | `$3,739.45` | `9.30%` |
| `$522,385` | `$626,864` | `$42,802.15` | `10.30%` |
| `$626,864` | `$1,044,771` | `$53,563.49` | `11.30%` |
| `$1,044,771` | `& OVER` | `$100,786.98` | `12.30%` |

#### 1C. Exemption Credits (`ftb.taxnews-2026-10.2026`, "2026 Indexing")
- **Personal (`ca.f540.l7`):** **`$158`** per qualifying person (`$316` for MFJ/QSS both eligible; 2025: `$153 / $306`). Claimable dependents (`ca.f540.l6`) are excluded.
- **Senior 65+ (`ca.f540.l9`, `dob <= 1962-01-01`):** **`$158`** per qualifying senior (`$316` if both MFJ spouses qualify; `ftb.taxnews-2026-10.2026` explicitly reports `$316` joint personal/senior credit).
- **Blind (`ca.f540.l8`):** **`$158`** per qualifying blind person (`R&TC § 17054` parity with personal/senior credit; note `ftb.taxnews-2026-10.2026` summary table lists personal/senior/dependent and defers complete exemption details to late December 2026 — emit non-blocking `Info` if `l8.count > 0` pending late-December FTB Booklet verification).
- **Dependent (`ca.f540.l10`):** **`$491`** per qualifying dependent (`2025: $475`).
- **AGI Phaseout Boundary (`ca.f540.l32`):** Under `R&TC § 17054(d)`, exemption credits phase out by `$6` per exemption per `$2,500` (`$1,250` MFS) ceiling step above an indexed federal-AGI threshold. Because `ftb.taxnews-2026-10.2026` has **not yet published the 2026 indexed phaseout thresholds**, the engine sets `ca.f540.l32 = ca.f540.l11` when federal AGI (`ca.f540.l13`) is at or below the TY2025 threshold floor (`$252,203` Single/MFS; `$378,310` HOH; `$504,411` MFJ/QSS — strictly conservative since 2026 CCPI is `+3.4%`), and **emits `Unsupported`** whenever `ca.f540.l13` exceeds that floor (and `l11 > $0`).

#### 1D. Nonrefundable Renter's Credit (`ftb.taxnews-2026-10.2026`; `ftb.p540.2025`, pp. 25–26)
- **2026 California AGI (`ca.f540.l17`) Caps (inclusive `<=`):**
  - **Single or MFS (`single`, `mfs`):** **`$55,830` or less** (2025: `$53,994`).
  - **MFJ, HOH, or QSS (`mfj`, `hoh`, `qss`):** **`$111,660` or less** (2025: `$107,988`).
- **Credit Amounts (`ca.f540.l46`):** **`$60`** (Single; MFS standard; MFJ where one spouse claimed homeowner's exemption and spouses lived apart all year), **`$120`** (MFJ, HOH, QSS; MFS shared-rental full election when both qualify and other spouse claims `$0`).

#### 1E. Behavioral Health Services Tax (`ftb.i540es.2026`, Section D)
- **Line 62 (`ca.f540.l62`):** `round(0.01 * max(0, ca.f540.l19 - $1,000,000))` (`1%` on California taxable income exceeding `$1,000,000`).

---

### 2. Form 540 Core Line Flow (`ca.f540.*` & `ca.summary.*`)

| Line ID | Label / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- |
| `ca.f540.l1.single` .. `l5.survivor` | Filing status checkboxes (`ca.filing_status` / `us.filing_status`) | boolean | `ftb.blank.f540.2025`, p. 1 |
| `ca.f540.l6` | Claimed as dependent (`ca.exemptions.taxpayer.can_be_claimed_as_dependent \|\| (mfj && spouse)`) | boolean | `ftb.blank.f540.2025`, p. 1 |
| `ca.f540.l7` .. `l11` | `l7 = l7.count * $158`; `l8 = l8.count * $158`; `l9 = l9.count * $158`; `l10 = l10.count * $491`; `l11 = l7 + l8 + l9 + l10` | whole dollars | `ftb.taxnews-2026-10.2026` |
| `ca.f540.l12`, `l13` | `l12 = sum(us.w2.*.box16)`; `l13 = us.f1040.l11b` (federal AGI) | whole dollars | `ftb.blank.f540.2025`, p. 1 |
| `ca.f540.l14` .. `l17` | `l14 = max(0, schca.s1.l27.b) + max(0, -schca.s1.l27.c)`; `l15 = l13 - l14`; `l16 = max(0, schca.s1.l27.c) + max(0, -schca.s1.l27.b)`; `l17 = l15 + l16` (CA AGI) | whole dollars | `ftb.p540.2025`, pp. 13, 66 |
| `ca.f540.l18`, `l19` | `l18 = ca.schca.s2.l30` (`$5,900` / `$11,800` std ded or CA-only itemized); `l19 = max(0, l17 - l18)` | whole dollars | `ftb.taxnews-2026-10.2026` |
| `ca.f540.l31` .. `l35` | `l31 = schedule_tax(l19)` (`Info` if `0 < l19 <= $100k`); `l32 = l11` (`Unsupported` if `l13 > TY2025 floor`); `l33 = max(0, l31 - l32)`; `l34 = $0` (`Unsupported` if supplied); `l35 = l33 + l34` | whole dollars | `ftb.taxnews-2026-10.2026` |
| `ca.f540.l40`, `l43..l48` | `l40, l43..l45` (`Unsupported` if supplied); `l46 = renters_credit` (`$60 / $120` if `l17 <= $55,830 / $111,660`); `l47 = sum(l40..l46)`; `l48 = max(0, l35 - l47)` | whole dollars | `ftb.taxnews-2026-10.2026` |
| `ca.f540.l61` .. `l64` | `l61` AMT (`Unsupported` if supplied); `l62 = round(0.01 * max(0, l19 - $1,000,000))`; `l63` other taxes (`Unsupported` if supplied); `l64 = l48 + l61 + l62 + l63` | whole dollars | `ftb.i540es.2026`, Sec. D |
| `ca.f540.l71` .. `l78` | `l71 = CA withholding`; `l72 = ca.estimated_payments_made`; `l73 = ca.withholding_592b_593`; `l74..l77` (`Unsupported` if supplied); `l78 = sum(l71..l77)` | whole dollars | `ftb.p540.2025`, pp. 16–17 |
| `ca.f540.l91` .. `l100` | `l91` use tax (`$0` if `none`, or worksheet); `l92 = $0` (requires `ca.health_coverage.full_year == true`); `l93 = max(0, l78 - l91)`; `l94 = max(0, l91 - l78)`; `l95 = max(0, l93 - l92)`; `l96 = max(0, l92 - l93)`; `l97 = max(0, l95 - l64)`; `l98 <= l97`; `l99 = l97 - l98`; `l100 = max(0, l64 - l95)` | whole dollars | `ftb.p540.2025`, pp. 17–19 |
| `ca.f540.l110` .. `l115` | `l110 = sum(ca.contributions.*)`; `l111 = max(0, l94 + l96 + l100 + l110 - l99)`; `l112, l113` (`Unsupported` if non-zero); `l114 = max(0, l111 + l112 + l113 - max(0, l99 - l110))`; `l115 = max(0, l99 - l110 - l112 - l113)` | whole dollars | `ftb.p540.2025`, pp. 19–21 |
| `ca.summary.*` | `ca.summary.agi = ca.f540.l17`; `ca.summary.total_tax = ca.f540.l64`; `ca.summary.refund_or_owed = ca.f540.l115 - ca.f540.l114` | whole dollars | `crates/t4a-ca-2025/src/f540nr.rs` |

---

### 3. Schedule CA (540) 2026 Conformity: SB 711, SB 1435 & OBBBA (`P.L. 119-21`)

1. **SB 711 & SB 1435 (`Jan 1, 2025` Specified IRC Conformity Date; `ftb.taxnews-2026-10.2026`):**
   - `SB 711` (Ch. 231, Stats. 2025) and technical maintenance `SB 1435` (Ch. 233, Stats. 2026, enacted Sept. 14, 2026) set California's general IRC conformity date to **January 1, 2025** for taxable years beginning on or after January 1, 2025.
   - `SB 1435` explicitly confirms: (a) CalEITC disqualified investment income base remains `$3,400` (statutory base prior to indexing, decoupled from federal changes); (b) nonconformity to `IRC § 163(j)` business interest limitation; (c) conformity to CARES Act `§ 2304` excess business loss clarification (excluding employee services).
2. **Nonconformity to OBBBA (`P.L. 119-21`, enacted July 4, 2025 — post-`Jan 1, 2025`):**
   - **Below-AGI Federal Deductions (`§ 170(p)`, Schedule 1-A, `§ 199A`):** Federal `§ 170(p)` non-itemizer cash charity (`$1,000 / $2,000`), Schedule 1-A deductions (`§ 151(d)(5)(C)` `$6,000` senior, `§ 224` tips, `§ 225` overtime, `§ 163(h)(4)` car loan interest), and `§ 199A` QBID (including `$400` minimum) are deducted *below* federal AGI (`us.f1040.l11b`). Because Form 540 Line 13 starts at `us.f1040.l11b`, none reduce CA AGI or CA taxable income, and **no Schedule CA Part I addback is required**.
   - **HSA Nonconformity (`IRC § 223`):** California still never conforms to HSAs: W-2 box 12 code `W` -> `ca.schca.l1h.c`; `us.sch1.l13` -> `ca.schca.s1.l13.b`; `ca.hsa.interest` -> `ca.schca.l2b.c`; `ca.hsa.dividends` -> `ca.schca.l3b.c`; `us.sch1.l8f` -> `ca.schca.s1.l8f.b`.
   - **Other Standard Schedule CA Part I Lines:** `ca.schca.l2b.b` (`us.1099-int.*.box3` U.S. Treasury interest subtraction); `ca.schca.l2b.c` (`ca.interest.other_state_municipal` addition); `ca.schca.l6b.b = us.f1040.l6b` (100% Social Security exclusion); `ca.schca.s1.l1.b = us.sch1.l1` (100% state tax refund subtraction); `ca.schca.s1.l7.b = us.sch1.l7` (100% unemployment subtraction); `ca.schca.s1.l11.b = us.sch1.l11` (educator expense disallowance); post-2018/pre-2026 alimony (`ca.schca.s1.l2a.c` / `l19a.c`).
   - **Schedule CA Part II Itemized Deductions (When CA-Only Itemizing with `us.f1040.itemizes == false`):**
     - `ca.schca.s2.l5a.b` excludes 100% of state/local income taxes; `ca.schca.s2.l7` allows uncapped property taxes (nonconforming to federal `P.L. 119-21 § 70120` `$40,400 / $20,200` phased SALT cap).
     - `ca.schca.s2.l14` applies CA `50%` federal-AGI charitable cap (`30%/20%` noncash/cap-gain) **without** `P.L. 119-21`'s `0.5%` AGI floor (`§ 170(b)(1)(I)`) or `2/37` cap (`§ 68`).
     - `ca.schca.s2.l19..l25` retains pre-TCJA `2%` federal-AGI miscellaneous itemized deductions.

---

## Conditions and Edge Cases (Explicit `Unsupported` Boundaries)

Returns triggering any of the following MUST emit an `Unsupported` diagnostic:
1. **Unpublished 2026 FTB Tables & Thresholds (Pending Late-December 2026 FTB Booklets):**
   - **Exemption Credit AGI Phaseout (`ca.f540.l32`)** and **Itemized Deduction Limitation (`ca.schca.s2.l29`)** whenever `ca.f540.l13` exceeds the TY2025 threshold floor (`$252,203` Single/MFS; `$378,310` HOH; `$504,411` MFJ/QSS).
   - **Dependent Standard Deduction (`ca.f540.l6 == true`):** 2026 dependent minimum and earned-income add-on not published in `ftb.taxnews-2026-10.2026`.
   - **CalEITC, YCTC, and FYTC (`Form FTB 3514`, Lines 75–77):** 2026 indexed EITC/YCTC/FYTC tables and phaseout thresholds not published in `ftb.taxnews-2026-10.2026` (plus SB 1435 `$3,400` investment-income base note).
   - **Child and Dependent Care Expenses Credit (`Form FTB 3506`, Line 40):** Any claim (`> $0` or `ca.ftb3506.qualified_expenses > $0` / `ca.f3506.*`) pending 2026 Form FTB 3506 release.
   - **Estimated Use Tax Lookup Table (`ca.f540.l91`):** `ca.use_tax.method == "lookup_table"` pending 2026 FTB 540 Booklet table (`"none"` and `"worksheet"` remain supported).
2. **Federal Itemized Deductions (`us.f1040.itemizes == true`):** Kept `Unsupported` in `f540-core` until Schedule CA Part II is updated for TY2026 federal Schedule A line shifts ([`phase2-forms.md`](../us/phase2-forms.md)) and late-December 2026 FTB itemized phaseout thresholds.
3. **Out-of-Scope California Forms & Regimes:** Form 540NR / Schedule CA (540NR) (`part_year_resident` / `nonresident`), Form FTB 5805 (`l113`), Form FTB 3532 (if HOH claimed without FTB 3532 confirmation), Form FTB 3853 (if `ca.health_coverage.full_year != true`), Schedule P AMT (`l61`), Schedule G-1 / FTB 5870A (`l34`), Form FTB 3800 / 3803 (kiddie tax), Form FTB 3801 / 3885A (passive loss / depreciation / `§ 163(j)`), RDP pro-forma returns (`ca.is_registered_domestic_partner`), and **CA paper PDF export** (pending 2026 FTB blank PDFs).

---

## Worked Examples (Become Tests)

All numbers below are hand-derived and verified with exact Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: Single W-2 + HSA Nonconformity (`Code W` + Direct Deduction + Interest) + Treasury Interest + Renter's Credit (`$55,830` Cap)
- **Facts:** Single, age 32, full-year CA resident, not dependent, rented CA apartment all year (`paid_rent_half_year = true`), full-year health coverage. W-2 box 1 `$48,000` (box 12 `W` `$3,500`, box 16 `$48,000`, box 17 `"CA"` `$1,200`); 1099-INT box 1 `$900` (box 3 Treasury `$400`); direct HSA deduction (`us.sch1.l13`) `$1,000`; `ca.hsa.interest = $150`; federal `§ 170(p)` charity `$500` (ignored in CA).
- **Lines:** `l13 = $47,900`. Schedule CA: `l1h.c = $3,500`, `l2b.b = $400`, `l2b.c = $150`, `s1.l13.b = $1,000` -> `s1.l27.b = -$600`, `s1.l27.c = $3,650`. `l14 = $0`, `l16 = $4,250`, **`l17 (CA AGI) = $52,150`**. `l18 = $5,900`, **`l19 = $46,250`** (`<= $100k` -> `Info` note). Schedule X: `$1,056.74 + 0.06 * ($46,250 - $42,861) = $1,260.08` -> **`l31 = $1,260`**. Exemption (`l13 <= $252,203`): `l7 = l11 = l32 = $158`. `l33 = $1,102`. Renter's credit (`$52,150 <= $55,830`): **`l46 = $60`**. `l48 = l64 = $1,042`. `l71 = l78 = $1,200`. **`l115 (Refund) = $158`** (`ca.summary.refund_or_owed = $158`).

### Example 2: MFJ Seniors (`65+`) + 2 Dependents + OBBBA Overtime & `§ 170(p)` Nonconformity + Social Security Exclusion + Schedule Y
- **Facts:** MFJ, both age 66 (`dob = 1960-04-01`), 2 dependents, homeowner, full-year coverage. Taxpayer W-2 `$140,000` (includes `$10,000` box 12 `TT` overtime, box 17 `"CA"` `$6,500`); Spouse W-2 `"NV"` box 17 `$800` (ignored). Taxable Social Security (`us.f1040.l6b`) `$20,400`. `ca.interest.other_state_municipal = $1,200`. Federal Schedule 1-A overtime (`$10,000`), senior (`$10,776`), and `§ 170(p)` charity (`$2,000`) are below AGI.
- **Lines:** `l13 = $160,400`. Schedule CA: `l6b.b = $20,400`, `l2b.c = $1,200`. `l14 = $20,400`, `l16 = $1,200`, **`l17 (CA AGI) = $141,200`**. `l18 = $11,800`, **`l19 = $129,400`**. Schedule Y (`$118,996–$150,394`): `$4,109.92 + 0.08 * ($129,400 - $118,996) = $4,942.24` -> **`l31 = $4,942`**. Exemptions (`$160,400 <= $504,411`): `l7 = $316` (`2 * $158`), `l9 = $316` (`2 * $158`), `l10 = $982` (`2 * $491`), **`l11 = l32 = $1,614`**. `l33 = l48 = l64 = $3,328`. `l71 = $6,500`, **`l115 (Refund) = $3,172`**.

### Example 3: Head of Household + Unemployment & Refund Exclusions + Educator Disallowance + Renter's Credit Disqualified (`> $111,660`)
- **Facts:** HOH (FTB 3532 eligible), under 65, 1 dependent, rented all year, full-year coverage. W-2 `$115,000` (`"CA"` `$3,800`), unemployment (`us.sch1.l7`) `$4,500`, state tax refund (`us.sch1.l1`) `$1,100`, educator expenses (`us.sch1.l11`) `$350`.
- **Lines:** `l13 = $120,250`. Schedule CA: `s1.l1.b = $1,100`, `s1.l7.b = $4,500`, `s1.l11.b = $350` -> `s1.l27.b = $5,250`. `l14 = $5,250`, **`l17 (CA AGI) = $115,000`**. `l18 = $11,800`, **`l19 = $103,200`**. Schedule Z (`$102,356–$522,385`): `$3,739.45 + 0.093 * ($103,200 - $102,356) = $3,817.942` -> **`l31 = $3,818`**. Exemptions (`$120,250 <= $378,310`): `l7 = $158`, `l10 = $491`, **`l32 = $649`**. Renter's credit: `$115,000 > $111,660` -> **`l46 = $0`**. `l64 = $3,169`, `l71 = $3,800`, **`l115 (Refund) = $631`**.

### Example 4: High-Income Single Over `$1,000,000` — Behavioral Health Services Tax (`l62`) + Exemption Phaseout Boundary
- **Facts:** Single, under 65, no dependents, W-2 `$1,250,000` (`"CA"` `$140,000`), standard deduction `$5,900`, full-year coverage.
- **Lines:** `l13 = l17 = $1,250,000`, `l18 = $5,900`, **`l19 = $1,244,100`**. Schedule X (`> $768,213`): `$74,675.27 + 0.123 * ($1,244,100 - $768,213) = $133,209.371` -> **`l31 = $133,209`**. Behavioral Health Services Tax (`ftb.i540es.2026`): `0.01 * ($1,244,100 - $1,000,000)` -> **`l62 = $2,441`**. Because `l13 = $1,250,000 > $252,203` (TY2025 floor), `ca.f540.l32` emits `Unsupported` until late-December 2026 FTB phaseout thresholds are published (once published, `$158` reduces to `$0`, yielding `l64 = $135,650`).

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| CCPI Indexing Rate | `3.0%` | **`3.4%`** | `ftb.taxnews-2026-10.2026` |
| Standard Deduction | `$5,706` / `$11,412` | **`$5,900` / `$11,800`** | `ftb.taxnews-2026-10.2026` |
| Exemption Credits | `$153` (`$306` joint) / `$475` dep | **`$158`** (`$316` joint) / **`$491`** dep | `ftb.taxnews-2026-10.2026` |
| Tax Rate Schedules (`X/Y/Z`) | 2025 brackets | **Indexed +3.4%** (e.g., 1% top `$11,456/$22,912/$22,927`; 12.3% floor `$768,213/$1,536,426/$1,044,771`) | `ftb.taxnews-2026-10.2026` |
| Renter's Credit AGI Caps | `$53,994` / `$107,988` | **`$55,830` / `$111,660`** (`$60 / $120` credit unchanged) | `ftb.taxnews-2026-10.2026` |
| IRC Conformity Date | `Jan 1, 2025` (SB 711) | `Jan 1, 2025` + **SB 1435** (`Ch. 233, Stats. 2026`: `$3,400` CalEITC inv base, `§ 163(j)` nonconformity, CARES `§ 2304` EBL conformity) | `ftb.taxnews-2026-10.2026` |
| OBBBA (`P.L. 119-21`) | Schedule 1-A below AGI | Schedule 1-A + **`§ 170(p)`** charity + `§ 199A(i)` `$400` min below AGI; CA nonconforming (`0.5%` floor & `2/37` cap excluded) | `ftb.taxnews-2026-10.2026`; `congress.pl119-21.2025` |

---

## Open Questions

1. **Late-December 2026 FTB Releases Required Before Filing:** Printed 2026 California Tax Table (`<= $100,000`), 2026 Exemption Credit & Itemized Deduction AGI phaseout thresholds, 2026 dependent standard deduction minimum/add-on, 2026 blind exemption confirmation, 2026 CalEITC/YCTC/FYTC tables (Form FTB 3514), 2026 Form FTB 3506, 2026 Estimated Use Tax Lookup Table, 2026 Form FTB 5805, and 2026 blank fillable PDFs.
2. **TY2026 Blind Exemption Credit:** `ftb.taxnews-2026-10.2026` summary table explicitly lists personal (`$158` / `$316` joint), senior (`$316` joint), and dependent (`$491`) credits while noting complete exemption amounts publish in late December. Under `R&TC § 17054`, blind equals personal/senior (`$158`); confirm against `FTB 540 Booklet (2026)` when released.

---

## Verification log

- **Independent Reviewer & Date:** Second-person independent verification (`2026-11-23`) per [`docs/CONVENTIONS.md#specs`](../../docs/CONVENTIONS.md#specs).
- **Source Registry & Cache Audit:** Verified all 8 cited source IDs exist in `research/sources/*.toml` (`ca-2026.toml`, `ca-2025.toml`, `us-2025-params.toml`) and read cached 2026 primaries directly (`ftb.taxnews-2026-10.2026.html`, `ftb.i540es.2026.html`).
- **Primary Source Verification:**
  - Confirmed 2026 CCPI `+3.4%`, standard deductions (`$5,900 / $11,800`), personal/senior/dependent exemption credits (`$158 / $316 / $491`), Renter's Credit AGI caps (`$55,830 / $111,660`), all Tax Rate Schedules (`X`, `Y`, `Z`) brackets and base taxes, and SB 711 / SB 1435 conformity rules (`$3,400` CalEITC investment base, `§ 163(j)` nonconformity, CARES `§ 2304`) against `ftb.taxnews-2026-10.2026.html`.
  - Confirmed Behavioral Health Services Tax (`1%` over `$1,000,000` taxable income on `ca.f540.l62`) against `ftb.i540es.2026.html` Section D.
  - Confirmed no TY2025 phaseout thresholds are silently reused where `ftb.taxnews-2026-10.2026` omitted 2026 figures: returns with `ca.f540.l13` above the TY2025 floor (`$252,203 / $378,310 / $504,411`) emit `Unsupported` rather than extrapolating.
- **Canonical Node ID Cross-Check:** Verified all `ca.*` IDs against `crates/t4a-ca-2025/src/{rules.rs,credits.rs,charity.rs,f540nr.rs}` and `params.toml`.
- **Exact Computational Audit:** Verified exact cent continuity of all 27 brackets across Schedules `X`, `Y`, `Z` and recomputed all 4 Worked Examples (`Ex1 l115=$158`, `Ex2 l115=$3,172`, `Ex3 l115=$631`, `Ex4 l31=$133,209, l62=$2,441`) in Python `Decimal` (`ROUND_HALF_UP`) — zero numeric discrepancy.
- **Discrepancies Found & Fixed:**
  1. Replaced non-existent `ca.f3506.required` in Boundary #1 with canonical `ca.ftb3506.qualified_expenses > $0` / `ca.f3506.*` (matching `t4a-ca-2025/src/credits.rs`).
  2. Updated `us.f1040.itemizes == true` rationale (Input & Boundary #2) to cross-reference [`phase2-forms.md`](../us/phase2-forms.md) while keeping CA `us.f1040.itemizes == true` `Unsupported` pending 2026 Schedule CA Part II line-transfer adaptation and 2026 FTB itemized phaseout thresholds.
