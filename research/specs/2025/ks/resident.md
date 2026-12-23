# Form K-40: Kansas Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `k40` (Form K-40, Rev. 2025, with Schedule S Part A, full-year resident) |
| Sources | `ksdor.k40.2025`, `ksdor.ip25.2025`, `ksdor.schs.2025`, `ksdor.scha.2025`, `ksdor.k40v.2025`, `ksleg.ksa79_32_110.2025`, `ksleg.ksa79_32_117.2025`, `ksleg.ksa79_32_119.2025`, `ksleg.ksa79_32_121.2025`, `ksleg.ksa79_32_205.2025` |
| Author | Antigravity (W4a-Stage-A), 2026-11-21 |
| Verifier | Antigravity (W4a-Stage-B-HI-KS-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ksdor.k40.2025`, `ksdor.ip25.2025`, `ksdor.schs.2025`, `ksleg.ksa79_32_110.2025`, `ksleg.ksa79_32_117.2025`, `ksleg.ksa79_32_119.2025`, `ksleg.ksa79_32_121.2025`, `ksleg.ksa79_32_205.2025`, `crates/t4a-states-2025/params/ks.toml`, Z3 `[tax_brackets]`, Tax Table + Worksheet monotonicity sweep (`$0..$1M`), conformance readiness (`Check 3`, `Check 6`, `Check 8`), and all 6 `ks` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Full-year Kansas resident monetary core on Form K-40 and Schedule S Part A (Tier 1): federal AGI starting point (`us.f1040.l11a`), Schedule S Part A additions (`A1` non-Kansas state/municipal bond interest, `A2` KPERS employee contributions) and subtractions (`A10` 100% federally taxable Social Security benefits regardless of AGI per 2024 SB 1, `A11` KPERS lump-sum rollovers, `A12` U.S. government obligations interest, `A13` state/local income tax refund included in FAGI, `A14` KPERS/federal civil service/military/RRB/Regents exempt retirement benefits), Kansas standard deduction (`$3,605` Single; `$8,240` MFJ; `$4,120` MFS; `$6,180` HoH/QSS + `$850` Single/HoH/QSS or `$700` MFJ/MFS per 65+ or blind box), SB 1 increased Kansas personal exemption (`$18,320` MFJ; `$9,160` Single/MFS/HoH/QSS + `$2,320` additional for HoH/QSS + `$2,320` per dependent + `$2,320` additional for child born in 2025 / stillbirth / 100% permanent VA disabled veteran), 2-bracket tax schedule (`5.20%` and `5.58%` under 2024 SB 1; Tax Table `<= $100,000` and Tax Computation Worksheet `> $100,000`), Kansas Child and Dependent Care Credit (`Line 14`, 50% of federal Form 2441 credit, nonrefundable for residents), Kansas Earned Income Tax Credit (`Line 17` nonrefundable + `Line 22` refundable excess, 17% of federal EITC for full-year residents), Kansas W-2/1099 withholding (`Line 19`), estimated/prior-year/extension payments (`Lines 20–21`), voluntary checkoffs (`Lines 35–42`), and balance due / overpayment / credit forward / refund (`Lines 28–43`). Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`Schedule S` Part B, `Lines 9–10`), credit for taxes paid to other states (`Line 13`), local intangibles tax (`ks.local_tax_applicable`), Kansas itemized deductions (`Schedule A` / `Line 4` itemized election or MFS spouse itemizing), complex Schedule S Part A additions/subtractions (`A3–A8`, `A15–A25` including K-120EX expensing, IRC § 163(j), First-Time Home Buyer / Adoption savings, 529/ABLE modifications, GILTI), lump-sum distribution tax (`Line 11`, Form 4972), Schedule K tax credits (`Lines 15, 23`), K-120S pass-through entity credit (`Line 25`, Form K-9), and interest/penalties/Schedule K-210 (`Lines 29–31`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ks.taxpayer.name.*`, `ks.taxpayer.ssn` | String | Taxpayer name and SSN | `ksdor.k40.2025` p.1 |
| `ks.spouse.name.*`, `ks.spouse.ssn` | String | Spouse name and SSN (if married) | `ksdor.k40.2025` p.1 |
| `ks.taxpayer.street`, `city`, `state`, `zip`, `county`, `school_district` | String | Mailing address, county abbreviation, school district number | `ksdor.k40.2025` p.1 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (federal `qss` checks Head of Household on K-40) | `ksdor.k40.2025` p.1; `ksdor.ip25.2025` p.6 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ (`dob < 1961-01-02`) | `ksdor.ip25.2025` p.6 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Boolean | Legally blind (`$850` / `$700` additional standard deduction) | `ksdor.ip25.2025` p.6; `ksleg.ksa79_32_119.2025` |
| `us.taxpayer.ssn_valid_for_employment`, `us.spouse.ssn_valid_for_employment` | Boolean | Valid SSN required for Kansas credits (Lines 14, 17, 22) | `ksdor.ip25.2025` p.8 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes (forces Kansas itemizing) | `ksdor.ip25.2025` p.6 |
| `us.dependents.count` | Integer | Number of federal dependents (`$2,320` exemption each) | `ksdor.k40.2025` p.1; `ksdor.ip25.2025` p.6 |
| `us.person.<n>.dob` | Date | Dependent DOB (checks if child born in 2025 for extra `$2,320` exemption) | `ksdor.k40.2025` p.1; `ksleg.ksa79_32_121.2025` |
| `us.f1040.l6b` | Money | Federally taxable Social Security benefits (100% subtracted on `Sch S A10`) | `ksdor.schs.2025` p.1 Line A10; `ksdor.ip25.2025` p.11 |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `ksdor.k40.2025` p.2 Line 1 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (basis for 17% KS EITC) | `ksdor.ip25.2025` p.8; `ksleg.ksa79_32_205.2025` |
| `us.f2441.l11` | Money | Federal credit for child and dependent care expenses (basis for 50% KS Line 14 credit) | `ksdor.ip25.2025` p.8 Line 14 |
| `us.sch1.l1` | Money | Taxable state/local income tax refund included in FAGI | `ksdor.schs.2025` p.1 Line A13; `ksdor.ip25.2025` p.12 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `.box17` | String / Money | State postal code (`"KS"`) and KS income tax withheld | `ksdor.k40.2025` p.2 Line 19; `ksdor.ip25.2025` p.8 |
| `us.1099-int.*.box3` | Money | Interest on U.S. government obligations (Treasury bills/notes, Savings Bonds; excludes FNMA/GNMA/FHLMC) | `ksdor.schs.2025` p.1 Line A12; `ksdor.ip25.2025` pp.11–12 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `ksdor.ip25.2025` p.11 Line A12 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding on 1099/W-2G where state == `"KS"` | `ksdor.k40.2025` p.2 Line 19; `t4a-states-common` |

### Kansas State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ks.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `ksdor.k40.2025` p.1; `register_tier1_resident_interview` |
| `ks.estimated_payments` | Money | 2025 KS estimated tax payments and 2024 overpayment credited forward (Line 20) | `ksdor.k40.2025` p.2 Line 20; `register_tier1_resident_interview` |
| `ks.other_state_credit_claimed` | Boolean | Claiming Line 13 credit for taxes paid to another state | `ksdor.k40.2025` p.2 Line 13; `register_tier1_resident_interview` |
| `ks.local_tax_applicable` | Boolean | Subject to Kansas local intangibles tax (administered locally outside K-40) | `register_tier1_resident_interview` |
| `ks.extension_payments` | Money | Amount paid with Kansas extension (Line 21, default `$0`) | `ksdor.k40.2025` p.2 Line 21 |
| `ks.oos_muni_interest` | Money | Non-Kansas state/municipal bond interest taxable to KS (`Sch S A1`, default `$0`) | `ksdor.schs.2025` p.1 Line A1; `ksdor.ip25.2025` p.11 |
| `ks.kpers_contributions` | Money | Employee contributions to KPERS shown on W-2 (`Sch S A2`, default `$0`) | `ksdor.schs.2025` p.1 Line A2; `ksdor.ip25.2025` p.11 |
| `ks.exempt_pension` | Money | Exempt public/government/KPERS/military/RRB retirement benefits (`Sch S A14`, default `$0`) | `ksdor.schs.2025` p.1 Line A14; `ksdor.ip25.2025` p.12 |
| `ks.kpers_lump_sum_rollover` | Money | Exempt KPERS lump-sum rollover distributions (`Sch S A11`, default `$0`) | `ksdor.schs.2025` p.1 Line A11; `ksdor.ip25.2025` p.11 |
| `ks.disabled_veteran_exemptions` | Integer | Count of 100% permanent VA-rated service-connected disabled veterans (default `0`) | `ksdor.k40.2025` p.1; `ksdor.ip25.2025` p.6 |
| `ks.stillborn_exemptions` | Integer | Count of qualifying 2025 stillbirths with certificate (default `0`) | `ksdor.k40.2025` p.1; `ksdor.ip25.2025` p.6 |
| `ks.refund.apply_to_estimated_tax` | Money | Amount of overpayment on Line 33 applied to 2026 estimated tax (Line 34, default `$0`) | `ksdor.k40.2025` p.2 Line 34; `ksdor.ip25.2025` p.9 |
| `ks.donations.*` | Money | Voluntary checkoffs on Lines 35–42 (default `$0`) | `ksdor.k40.2025` p.2 Lines 35–42 |
| `ks.unsupported.*` | Any | Escape-hatch marker for out-of-scope Kansas items (`ks.scope`) | Engine boundary convention |

## Lines

### Schedule S Part A: Modifications to Federal AGI

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ks.schs.a1` | Non-Kansas state & muni bond interest | `ks.oos_muni_interest` (default `$0`) | whole dollars | `ksdor.schs.2025` p.1 Line A1; `ksdor.ip25.2025` p.11 |
| `ks.schs.a2` | KPERS contributions | `ks.kpers_contributions` (default `$0`) | whole dollars | `ksdor.schs.2025` p.1 Line A2; `ksdor.ip25.2025` p.11 |
| `ks.schs.a9` | Total additions to federal AGI | `a1 + a2` (`Unsupported` if `a3..a8` supplied > 0) | whole dollars | `ksdor.schs.2025` p.1 Line A9 |
| `ks.schs.a10` | Social Security benefits | `us.f1040.l6b` (100% exempt regardless of AGI) | whole dollars | `ksdor.schs.2025` p.1 Line A10; `ksdor.ip25.2025` p.11; `ksleg.ksa79_32_117.2025` |
| `ks.schs.a11` | KPERS lump sum rollover distributions | `ks.kpers_lump_sum_rollover` (default `$0`) | whole dollars | `ksdor.schs.2025` p.1 Line A11; `ksdor.ip25.2025` p.11 |
| `ks.schs.a12` | Interest on U.S. Government obligations | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)` | whole dollars | `ksdor.schs.2025` p.1 Line A12; `ksdor.ip25.2025` pp.11–12 |
| `ks.schs.a13` | State or local income tax refund | `us.sch1.l1` | whole dollars | `ksdor.schs.2025` p.1 Line A13; `ksdor.ip25.2025` p.12 |
| `ks.schs.a14` | Exempt retirement benefits | `ks.exempt_pension` (KPERS, CSRS/FERS, TSP, military, RRB, KS Regents/Washburn) | whole dollars | `ksdor.schs.2025` p.1 Line A14; `ksdor.ip25.2025` p.12 |
| `ks.schs.a26` | Total subtractions from federal AGI | `a10 + a11 + a12 + a13 + a14` (`Unsupported` if `a15..a25` supplied > 0) | whole dollars | `ksdor.schs.2025` p.1 Line A26 |
| `ks.schs.a27` | Net modification to federal AGI | `ks.schs.a9 - ks.schs.a26` (signed; transfers to `ks.k40.l2`) | whole dollars | `ksdor.schs.2025` p.1 Line A27 |

### Form K-40: Income, Deductions, Tax, Credits, and Refund / Balance Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ks.k40.l1` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | `ksdor.k40.2025` p.2 Line 1 |
| `ks.k40.l2` | Modifications (from Sch. S, line A27) | `ks.schs.a27` | whole dollars | `ksdor.k40.2025` p.2 Line 2 |
| `ks.k40.l3` | Kansas adjusted gross income (KAGI) | `ks.k40.l1 + ks.k40.l2` | whole dollars | `ksdor.k40.2025` p.2 Line 3 |
| `ks.k40.l4` | Standard deduction (or itemized) | Base (`$3,605` `single`, `$8,240` `mfj`, `$4,120` `mfs`, `$6,180` `hoh`/`qss`) + `$850` (`single`/`hoh`/`qss`) or `$700` (`mfj`/`mfs`) per 65+/blind box (`Unsupported` if KS Schedule A itemizing elected or `us.spouse.itemizes_separate`) | whole dollars | `ksdor.k40.2025` p.2 Line 4; `ksdor.ip25.2025` p.6; `ksleg.ksa79_32_119.2025` |
| `ks.k40.l5` | Exemption allowance | Base (`$18,320` `mfj`; `$9,160` `single`/`mfs`/`hoh`/`qss`) + (`$2,320` if `hoh`/`qss`) + (`$2,320 * us.dependents.count`) + (`$2,320 * born_in_2025_dependents`) + (`$2,320 * (ks.stillborn_exemptions + ks.disabled_veteran_exemptions)`) | whole dollars | `ksdor.k40.2025` pp.1–2 Line 5; `ksdor.ip25.2025` p.6; `ksleg.ksa79_32_121.2025` |
| `ks.k40.l6` | Total deductions | `ks.k40.l4 + ks.k40.l5` | whole dollars | `ksdor.k40.2025` p.2 Line 6 |
| `ks.k40.l7` | Kansas taxable income | `max(0, ks.k40.l3 - ks.k40.l6)` | whole dollars | `ksdor.k40.2025` p.2 Line 7 |
| `ks.k40.l8` | Kansas tax | If `l7 <= $100,000`: Tax Table (`$0..$25 -> $0`; `$26..$50 -> $2`; `$50` bands at `(lo + hi)/2` rounded half-away); if `l7 > $100,000`: Tax Computation Worksheet (`5.20%` up to `$23k`/`$46k`, `5.58%` excess) | whole dollars | `ksdor.k40.2025` p.2 Line 8; `ksdor.ip25.2025` pp.7, 27–34; `ksleg.ksa79_32_110.2025` |
| `ks.k40.l11` | Kansas tax on lump sum distributions | `$0` in Tier 1 (`Unsupported` if Form 4972 supplied > 0) | whole dollars | `ksdor.k40.2025` p.2 Line 11; `ksdor.ip25.2025` p.7 |
| `ks.k40.l12` | Total income tax | `ks.k40.l8 + ks.k40.l11` (residents skip Lines 9–10) | whole dollars | `ksdor.k40.2025` p.2 Line 12; `ksdor.ip25.2025` p.7 |
| `ks.k40.l13` | Credit for taxes paid to other states | `$0` in Tier 1 (`Unsupported` if `ks.other_state_credit_claimed`) | whole dollars | `ksdor.k40.2025` p.2 Line 13; `ksdor.ip25.2025` pp.7–8 |
| `ks.k40.l14` | Credit for child & dependent care | `round_dollars(us.f2441.l11 * 50%)` (residents with valid SSNs only, capped implicitly at `l12 - l13` via `l16` or floored at `0`) | whole dollars | `ksdor.k40.2025` p.2 Line 14; `ksdor.ip25.2025` p.8 |
| `ks.k40.l15` | Other credits (Schedules K-*) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ksdor.k40.2025` p.2 Line 15; `ksdor.ip25.2025` p.8 |
| `ks.k40.l16` | Subtotal | `max(0, ks.k40.l12 - l13 - l14 - l15)` | whole dollars | `ksdor.k40.2025` p.2 Line 16; `ksdor.ip25.2025` p.8 |
| `ks.k40.l17` | Earned Income Tax Credit (nonrefundable) | `min(ks.k40.l16, round_dollars(us.f1040.l27a * 17%))` (residents with valid SSNs only) | whole dollars | `ksdor.k40.2025` p.2 Line 17; `ksdor.ip25.2025` p.8; `ksleg.ksa79_32_205.2025` |
| `ks.k40.l18` | Total tax balance | `max(0, ks.k40.l16 - ks.k40.l17)` | whole dollars | `ksdor.k40.2025` p.2 Line 18 |
| `ks.k40.l19` | Kansas income tax withheld | `sum_state_w2_withholding("KS") + sum_state_1099_withholding("KS")` | whole dollars | `ksdor.k40.2025` p.2 Line 19; `ksdor.ip25.2025` p.8 |
| `ks.k40.l20` | Estimated tax paid | `ks.estimated_payments` | whole dollars | `ksdor.k40.2025` p.2 Line 20; `ksdor.ip25.2025` p.8 |
| `ks.k40.l21` | Amount paid with Kansas extension | `ks.extension_payments` | whole dollars | `ksdor.k40.2025` p.2 Line 21; `ksdor.ip25.2025` p.8 |
| `ks.k40.l22` | Refundable portion of EITC | `max(0, round_dollars(us.f1040.l27a * 17%) - ks.k40.l16)` | whole dollars | `ksdor.k40.2025` p.2 Line 22; `ksdor.ip25.2025` p.8 |
| `ks.k40.l23`–`l26` | Other refundable / PTE / amended | `$0` in Tier 1 (`Unsupported` if K-9 / refundable K-credit supplied > 0) | whole dollars | `ksdor.k40.2025` p.2 Lines 23–26; `ksdor.ip25.2025` pp.8–9 |
| `ks.k40.l27` | Total refundable credits & payments | `l19 + l20 + l21 + l22 + l23 + l24 + l25 - l26` | whole dollars | `ksdor.k40.2025` p.2 Line 27 |
| `ks.k40.l28` | Underpayment | `max(0, ks.k40.l18 - ks.k40.l27)` | whole dollars | `ksdor.k40.2025` p.2 Line 28 |
| `ks.k40.l32` | Amount You Owe | `ks.k40.l28 + l29 + l30 + l31 + sum(l35..l42)` (`l29..l31 = $0` in Tier 1; balance `< $5` need not be paid) | whole dollars | `ksdor.k40.2025` p.2 Line 32; `ksdor.ip25.2025` p.9 |
| `ks.k40.l33` | Overpayment | `max(0, ks.k40.l27 - ks.k40.l18)` | whole dollars | `ksdor.k40.2025` p.2 Line 33; `ksdor.ip25.2025` p.9 |
| `ks.k40.l34` | Credit forward to 2026 | `min(ks.k40.l33, max(0, ks.refund.apply_to_estimated_tax))` | whole dollars | `ksdor.k40.2025` p.2 Line 34; `ksdor.ip25.2025` p.9 |
| `ks.k40.l43` | Refund | `max(0, ks.k40.l33 - ks.k40.l34 - sum(l35..l42))` (overpayment `< $5` not refunded) | whole dollars | `ksdor.k40.2025` p.2 Line 43; `ksdor.ip25.2025` p.9 |
| `ks.summary.agi` | Kansas AGI | `ks.k40.l3` | whole dollars | `ksdor.k40.2025` p.2 Line 3 |
| `ks.summary.taxable_income` | Kansas taxable income | `ks.k40.l7` | whole dollars | `ksdor.k40.2025` p.2 Line 7 |
| `ks.summary.total_tax` | Kansas total tax balance | `ks.k40.l18` | whole dollars | `ksdor.k40.2025` p.2 Line 18 |
| `ks.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `ks.k40.l27 - ks.k40.l18` | whole dollars | `ksdor.k40.2025` p.2 Lines 28, 33 |

## Conditions and edge cases

1. **2024 SB 1 Two-Bracket Schedule (`ksdor.ip25.2025` pp. 7, 27–34; `ksleg.ksa79_32_110.2025`):**
   - For tax year 2024 and thereafter, Kansas replaced its 3-bracket schedule (`3.1% / 5.25% / 5.7%`) with two brackets:
     - **MFJ**: `5.20%` up to `$46,000`; `$2,392 + 5.58%` over `$46,000`.
     - **Single, HoH, MFS, and QSS** (`qss` files under HoH box on Form K-40 per `ip25.pdf` p. 6): `5.20%` up to `$23,000`; `$1,196 + 5.58%` over `$23,000`.
   - **Tax Table vs. Tax Computation Worksheet:** When `ks.k40.l7 <= $100,000`, Kansas uses the Tax Table (`$0–$25 -> $0`; `$26–$50 -> $2`; `$50`-wide bands `$51–$100,000` evaluated at `(lo + hi)/2` rounded half-away-from-zero). When `ks.k40.l7 > $100,000`, Kansas uses the Tax Computation Worksheet (`ip25` p. 34: `l7 * 5.58% - $87` Single/HoH/MFS/QSS or `l7 * 5.58% - $175` MFJ; note `$87` and `$175` are whole-dollar rounded versions of exact `$87.40` and `$174.80` in `K.S.A. § 79-32,110(a)`).
2. **SB 1 Increased Personal Exemptions (`ksdor.k40.2025` p. 1; `ksdor.ip25.2025` p. 6; `ksleg.ksa79_32_121.2025`):**
   - Base exemption increased from `$2,250`/person to **`$18,320` (MFJ)** and **`$9,160` (Single / MFS / HoH / QSS)**.
   - Additional **`$2,320`** for Head of Household (and federal QSS checking HoH).
   - **`$2,320`** per federal dependent claimed.
   - Additional **`$2,320`** for each qualifying dependent child born in 2025 (`born_in_year_additional`), each qualifying 2025 stillbirth (`stillborn_additional`), and each 100% permanently VA-rated service-connected disabled veteran (`disabled_veteran_additional`, new for TY2025).
   - Note: Even if a taxpayer can be claimed as a dependent by another taxpayer, they enter `0` for dependents on K-40 and retain the `$9,160` personal exemption (`ip25.pdf` p. 6).
3. **Standard Deduction & Age 65+/Blind Additions (`ksdor.ip25.2025` p. 6; `ksleg.ksa79_32_119.2025`):**
   - Base: `$3,605` Single; `$8,240` MFJ; `$4,120` MFS; `$6,180` HoH / QSS (`qss` uses HoH on Form K-40 per `ip25.pdf` p. 6).
   - Additional per qualifying 65+ (as of Jan. 1, 2026) or blind box checked: **`$850`** for Single/HoH/QSS (up to 2 boxes -> `$5,305` / `$7,880`); **`$700`** for MFJ/MFS (up to 4 boxes -> `$11,040` / `$6,920`).
   - Kansas allows itemizing on Kansas Schedule A even when taking the federal standard deduction, and vice versa (except MFS spouses must both itemize or both take the standard deduction).
4. **100% Social Security Exemption & Retirement Plans (`ksdor.ip25.2025` pp. 11–12; `ksleg.ksa79_32_117.2025`):**
   - **Social Security (`Sch S A10`)**: 2024 SB 1 repealed the `$75,000` federal AGI cliff, so 100% of federally taxable Social Security benefits (`us.f1040.l6b`) are subtracted regardless of AGI.
   - **Exempt Retirement (`Sch S A14`)**: 100% exempt for KPERS, Federal Civil Service (CSRS/FERS), U.S. Armed Forces, Thrift Savings Plan (TSP), U.S. Railroad Retirement Board (Tier I/II), Kansas Police & Firemen, Kansas Teachers, Kansas Regents/Washburn retirement annuities, and Kansas Highway Patrol/Judges. Private pensions, private 401(k)s, and IRAs remain **taxable** in Kansas (except KPERS lump-sum rollovers on `A11`).
   - **U.S. Obligations (`Sch S A12`)**: 100% exempt (direct U.S. Treasury/Savings Bonds; FNMA/GNMA/FHLMC remain taxable).
5. **Kansas Earned Income Tax Credit (`ksdor.ip25.2025` p. 8; `ksleg.ksa79_32_205.2025`):**
   - Available to **full-year Kansas residents only** with valid SSNs for taxpayer, spouse (if MFJ), and qualifying children: `17%` of federal EITC (`us.f1040.l27a`).
   - Nonrefundable portion up to `ks.k40.l16` goes on `ks.k40.l17`; any remaining excess goes on `ks.k40.l22` (refundable).
6. **Whole-Dollar Rounding (`ksdor.k40.2025` p. 2):** "ENTER AMOUNTS IN WHOLE DOLLARS ONLY." Line computations round to nearest whole dollar (`Money::round_dollars`).
7. **De Minimis Payment/Refund Thresholds (`ksdor.ip25.2025` p. 9):** A balance due under `$5` need not be paid, and an overpayment under `$5` is not refunded (may be applied to 2026 estimated tax or donated).
8. **Conformance & Scope Gate (`ks.scope`, `t4a-testkit::conformance` Checks 3 & 8):**
   - **Clean `$0`-income resident baseline (Check 3):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `ks.residency = "full_year_resident"` leaves all optional Kansas facts (`ks.local_tax_applicable`, `ks.other_state_credit_claimed`, `ks.estimated_payments`, `ks.oos_muni_interest`, `ks.kpers_contributions`, `ks.exempt_pension`, `ks.unsupported.*`, etc.) defaulting cleanly to `false`/`$0`. With `$0` income, `ks.k40.l7 = $0`, `ks.k40.l8 = $0`, `ks.summary.total_tax = $0`, and zero `Error` or `Unsupported` diagnostics are emitted.
   - **Scope gate (`ks.scope`):** `ks.scope` must read `ks.residency` (emitting `Diagnostic::unsupported` `"ks.residency"` when `!= "full_year_resident"`), `ks.other_state_credit_claimed` (emitting `Diagnostic::unsupported` `"ks.other_state_credit_claimed"` when `true`), `ks.local_tax_applicable` (emitting `Diagnostic::unsupported` `"ks.local_tax_applicable"` when `true` for local intangibles tax), `ks.unsupported.*` (including `ks.unsupported.test`), and out-of-scope Schedule A / Schedule S / Schedule K / Form K-9 / Form 4972 triggers so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 6 scenarios in `fixtures/states/2025/ks/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `ks-single-w2.toml` | Single W-2 | Single, W-2 `$60,040`, KS wh `$2,500` | `l3 = 60040`, `l4 = 3605`, `l5 = 9160`, `l7 = 47275`, `l8 = 2551`, `l18 = 2551`, `l28 = 51`, `l32 = 51` |
| `ks-mfj-dependents-eitc.toml` | MFJ + 2 dependents + 17% EITC | MFJ, W-2 `$32,275` (KS wh `$400`), 2 children (ages 10 & 7), federal EITC `$6,772` | `l4 = 8240`, `l5 = 22960` (`18320 + 4640`), `l7 = 1075`, `l8 = 56`, `l17 = 56`, `l18 = 0`, `l22 = 1095` (`17% * 6772 = 1151 - 56`), `l27 = 1495`, `l43 = 1495` |
| `ks-senior-ss-kpers.toml` | Single senior + SS (above $75k) + KPERS + private pension | Age 68, KPERS `$35,000` (`ks.exempt_pension`), private pension `$20,000` (KS wh `$600`), bank int `$29,990`, SS `$25,000` (taxable `$21,250`) | `l1 = 106240`, `A10 = 21250`, `A14 = 35000`, `l3 = 49990`, `l4 = 4455` (`3605 + 850`), `l5 = 9160`, `l7 = 36375`, `l8 = 1942`, `l28 = 1342` |
| `ks-investor-treasury-cg.toml` | HOH investor + Treasury + LTCG | HoH, 1 child, W-2 `$70,005` (KS wh `$2,500`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$15,000` | `l1 = 90005`, `A12 = 4000`, `l3 = 86005`, `l4 = 6180`, `l5 = 13800` (`9160 + 2320 + 2320`), `l7 = 66025`, `l8 = 3597`, `l28 = 1097` |
| `ks-high-earner.toml` | MFJ high-earner (> $100k worksheet) | MFJ, W-2 `$228,880` (KS wh `$10,500`), 1 child | `l4 = 8240`, `l5 = 20640` (`18320 + 2320`), `l7 = 200000`, `l8 = 10985`, `l28 = 485` |
| `ks-local-intangibles-unsupported.toml` | Local intangibles boundary | `ks.local_tax_applicable = true` | Emits `Unsupported` on `ks.local_tax_applicable` |

## Changes from prior year

- **2024 SB 1 (`ksleg.ksa79_32_110.2025`, `117`, `119`, `121`; `ksdor.ip25.2025`):** Enacted 2-bracket tax schedule (`5.20%` and `5.58%`), increased standard deduction (`$3,605`/`$8,240`/`$6,180`), increased personal exemptions (`$9,160`/`$18,320` + `$2,320` HoH + `$2,320`/dependent), and 100% Social Security exemption repealing the `$75,000` AGI cliff.
- **Disabled veteran exemption (`ksleg.ksa79_32_121.2025`; `ksdor.ip25.2025` p. 6):** Additional `$2,320` personal exemption for 100% permanently VA-rated service-connected disabled veterans effective tax year 2025 and thereafter.

## Open questions

- None for Tier 1 full-year resident Form K-40 computation; all parameters and formulas are directly verified in `ksdor.k40.2025`, `ksdor.ip25.2025`, `ksdor.schs.2025`, and `ksleg.ksa79_32_*`.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/ks-2025.toml`):** `cargo xtask fetch-sources --filter ks-2025.toml` verified all `10/10` primary KS-DOR / KS-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs/HTMLs & `crates/t4a-states-2025/params/ks.toml`:**
    - Verified Form K-40 (`ksdor.k40.2025` pp.1–2) and Schedule S (`ksdor.schs.2025` pp.1–2) line structure (`A1`–`A27`, `1`–`43`).
    - Verified `ksdor.ip25.2025` pp.6–12, 27–34 and `ksleg.ksa79_32_110.2025`, `117`, `119`, `121`, `205`: 2024 SB 1 two-bracket schedule (`5.20%`/`5.58%` over `$23k`/`$46k`, Tax Table `<= $100k` and Tax Computation Worksheet `> $100k` subtracting `$87`/`$175`), standard deduction (`$3,605` Single / `$8,240` MFJ / `$4,120` MFS / `$6,180` HoH & QSS + `$850`/`$700` age 65+/blind), SB 1 personal exemptions (`$9,160`/`$18,320` + `$2,320` HoH + `$2,320`/dep + `$2,320` born-in-2025/stillborn/100%-VA-disabled-veteran), 100% Social Security exemption regardless of AGI (SB 1 repeal of `$75k` cliff), KPERS/federal/military/RRB/Regents exempt retirement (`A14`), `17%` KS EITC (`Line 17`/`Line 22`), and `50%` resident Child & Dependent Care Credit (`Line 14`).
    - Verified `us.*` node IDs referenced in this spec exist in `crates/t4a-fed-2025/src/rules/`.
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `ks.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Python Tax Table (`<= $100k`) + Tax Computation Worksheet (`> $100k`) monotonicity sweep across `4,028` points in `$0..$1,000,000` confirmed `0` dips across all 5 filing statuses (`Check 6`).
    - Confirmed `Check 3` `$0`-income baseline readiness and `Check 8` `ks.scope` boundary (`ks.residency`, `ks.other_state_credit_claimed`, `ks.local_tax_applicable`, `ks.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/ks/*.toml`):** Verified all `[expected]` values are quoted TOML strings, cross-checked all state calculations against `ksdor.ip25.2025` Tax Table (`1,051–1,100` MFJ=`$56`, `36,351–36,400` Single=`$1,942`, `47,251–47,300` Single=`$2,551`, `66,001–66,050` HoH=`$3,597`) and Tax Computation Worksheet, and ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected): `6/6` passed (`0` failures, `0` unread facts, `0` derived-node fact bugs).
