# Form K-40: Kansas Resident Individual Income Tax Return — TY2026

**Status**: verified (independent review, 2026-11-26)

| | |
|---|---|
| Form | `k40` (Form K-40 with Schedule S Part A, full-year resident) |
| Sources | **2026 Primary:** `ksdor.k40.2026`, `ksdor.ip26.2026`, `ksdor.schs.2026`, `ksdor.scha.2026`, `ksdor.k40es.2026`, `ksdor.notice26_06.2026`, `ksdor.notice26_07.2026`, `ksdor.notice26_08.2026`, `ksdor.notice26_11.2026`, `ksleg.ksa79_32_110.2026`, `ksleg.ksa79_32_110c.2026`, `ksleg.ksa79_32_117.2026`, `ksleg.ksa79_32_119.2026`, `ksleg.ksa79_32_121.2026`, `ksleg.ksa79_32_205.2026` |
| Author | Antigravity (Wave 3B Sources & Specs Author), 2026-11-26 |
| Verifier | Independent Wave 3B Specs Verifier, 2026-11-26; updated 2026-12-28 for published 2026 Form K-40 — verified by independent TY2026 Spec Verifier, 2026-12-28 |
| Scope | Full-year Kansas resident monetary core on Form K-40 and Schedule S Part A (Tier 1): federal AGI starting point (`us.f1040.l11a`), Schedule S Part A additions (`A1` non-Kansas state/municipal bond interest, `A2` KPERS employee contributions) and subtractions (`A10` 100% federally taxable Social Security benefits regardless of AGI, `A11` KPERS lump-sum rollovers, `A12` U.S. government obligations interest, `A13` state/local income tax refund included in FAGI, `A14` KPERS/federal civil service/military/RRB/Regents exempt retirement benefits), Kansas standard deduction (`$3,605` Single; `$8,240` MFJ; `$4,120` MFS; `$6,180` HoH/QSS + `$850` Single/HoH/QSS or `$700` MFJ/MFS per 65+ or blind box), Kansas personal exemption (`$18,320` MFJ; `$9,160` Single/MFS/HoH/QSS + `$2,320` HoH/QSS + `$2,320` per dependent + `$2,320` per 2026 live birth / stillbirth / 100% permanent VA disabled veteran), 2-bracket tax schedule (`5.20%` and `5.58%`; confirmed unchanged by `ksdor.notice26_11.2026` and `ksdor.k40es.2026`; Tax Table `<= $100,000` and Tax Computation Worksheet `> $100,000`), Kansas Child and Dependent Care Credit (`Line 14`, 50% of federal Form 2441 credit, nonrefundable for residents), Kansas Earned Income Tax Credit (`Line 17` nonrefundable + `Line 22` refundable excess, `17%` of federal EITC), Kansas W-2/1099 withholding (`Line 19`), estimated/prior-year/extension payments (`Lines 20–21`), voluntary checkoffs (`Lines 35–42`), and balance due / overpayment / credit forward / refund (`Lines 28–43`). **Explicitly unsupported (must emit `Unsupported` diagnostic):** part-year resident or nonresident (`Schedule S` Part B, `Lines 9–10`), credit for taxes paid to other states (`Line 13`), local intangibles tax (`ks.local_tax_applicable`), Kansas itemized deductions (`Schedule A`), complex Schedule S Part A items (`A3–A8`, `A15–A25`), lump-sum distribution tax (`Line 11`, Form 4972), Schedule K tax credits (`Lines 15, 23` — including **new TY2026–2028 Gun & Ammunition Storage Tax Credit** under `ksdor.notice26_06.2026`), K-120S pass-through entity credit (`Line 25`, Form K-9), and interest/penalties/Schedule K-210 (`Lines 29–31`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (`qss` uses HoH on K-40) | `ksdor.k40es.2026` p.2; `ksdor.ip25.2025` p.6 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Age 65+ as of Jan. 1, 2027 (`dob < 1962-01-02`) | `ksleg.ksa79_32_119.2026`; `ksdor.ip25.2025` p.6 (+1 yr) |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Boolean | Legally blind (`$850` / `$700` additional std. ded.) | `ksleg.ksa79_32_119.2026` (b) |
| `us.taxpayer.ssn_valid_for_employment`, `us.spouse.ssn_valid_for_employment` | Boolean | Valid SSN required for KS credits (`Lines 14, 17, 22`) | `ksdor.ip25.2025` p.8 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes (forces Kansas itemizing) | `ksdor.ip25.2025` p.6 |
| `us.dependents.count`, `us.person.<n>.dob` | Integer / Date | Federal dependents (`$2,320` each) and 2026 live births (`born_in_2026`, extra `$2,320`) | `ksleg.ksa79_32_121.2026` (a)(3)–(4) |
| `us.f1040.l6b`, `l11a`, `l27a`, `us.f2441.l11`, `us.sch1.l1` | Money | Taxable SS (`A10`), FAGI (`Line 1`), Federal EITC (`17%` KS EITC), Federal Child Care (`50%` `Line 14`), state refund (`A13`) | `ksleg.ksa79_32_117.2026`; `ksleg.ksa79_32_205.2026`; `ksdor.ip25.2025` |
| `us.w2.*.box15`/`.box17`, `us.1099-int.*.box3`, `us.1099-oid.*.box8`, `us.1099-*` | String / Money | KS state withholding (`"KS"`), U.S. obligations interest/OID (`A12`) | `ksdor.k40.2025` p.2; `ksdor.schs.2025` p.1 |
| `ks.residency`, `ks.estimated_payments`, `ks.other_state_credit_claimed`, `ks.local_tax_applicable` | Choice / Money / Bool | Residency gate, 2026 estimated payments (`Line 20`), other-state credit flag (`Line 13`), local intangibles tax flag | `ksdor.k40es.2026`; `ksdor.k40.2025` |
| `ks.extension_payments`, `ks.oos_muni_interest`, `ks.kpers_contributions`, `ks.exempt_pension`, `ks.kpers_lump_sum_rollover` | Money | Extension payments (`Line 21`), Schedule S inputs (`A1`, `A2`, `A14`, `A11`) | `ksdor.schs.2025` p.1; `ksdor.ip25.2025` pp.11–12 |
| `ks.disabled_veteran_exemptions`, `ks.stillborn_exemptions` | Integer | 100% permanent VA disabled veterans and 2026 stillbirths (`$2,320` each) | `ksleg.ksa79_32_121.2026` (a)(4)(B), (b)(2) |
| `ks.refund.apply_to_estimated_tax`, `ks.donations.*`, `ks.itemized_deductions`, `ks.k40.itemizes`, `ks.other_additions`, `ks.other_subtractions`, `ks.lump_sum_distribution_tax`, `ks.other_credits_claimed`, `ks.unsupported.*` | Money / Any | 2027 credit forward (`Line 34`), voluntary checkoffs (`Lines 35–42`), and `ks.scope` out-of-scope triggers (incl. Notice 26-06 Gun Storage credit via `ks.other_credits_claimed` / `ks.unsupported.*`) | `ksdor.k40.2025` p.2; `ksdor.notice26_06.2026` |

## Lines

### Schedule S Part A & Form K-40 Main Return

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ks.schs.a1`, `a2`, `a9` | Additions & Total Additions | `a1 = ks.oos_muni_interest`, `a2 = ks.kpers_contributions`, `a9 = a1 + a2` (`Unsupported` if `a3..a8 > 0`) | whole dollars | `ksleg.ksa79_32_117.2026` (b); `ksdor.schs.2025` |
| `ks.schs.a10`..`a14` | SS, KPERS rollover, U.S. int, Refund, Exempt pension | `a10 = us.f1040.l6b`, `a11 = kpers_lump_sum_rollover`, `a12 = sum(1099-int.*.box3) + sum(1099-oid.*.box8)`, `a13 = us.sch1.l1`, `a14 = ks.exempt_pension` | whole dollars | `ksleg.ksa79_32_117.2026` (c); `ksdor.schs.2025` |
| `ks.schs.a26`, `a27` | Total Subtractions & Net Modification | `a26 = a10 + a11 + a12 + a13 + a14` (`Unsupported` if `a15..a25 > 0`); `a27 = a9 - a26` | whole dollars | `ksdor.schs.2025` Lines A26–A27 |
| `ks.k40.l1`..`l3` | FAGI, Modifications, Kansas AGI | `l1 = us.f1040.l11a`, `l2 = ks.schs.a27`, `l3 = l1 + l2` | whole dollars | `ksdor.k40.2025` p.2 Lines 1–3 |
| `ks.k40.l4` | Standard deduction | Base (`$3,605` `single`, `$8,240` `mfj`, `$4,120` `mfs`, `$6,180` `hoh`/`qss`) + `$850` (`single`/`hoh`/`qss`) or `$700` (`mfj`/`mfs`) per 65+/blind box (`Unsupported` if KS Sch A or `us.spouse.itemizes_separate`) | whole dollars | `ksdor.k40es.2026` p.2; `ksleg.ksa79_32_119.2026` |
| `ks.k40.l5` | Exemption allowance | Base (`$18,320` `mfj`; `$9,160` `single`/`mfs`/`hoh`/`qss`) + (`$2,320` if `hoh`/`qss`) + `$2,320 * (us.dependents.count + born_in_2026 + ks.stillborn_exemptions + ks.disabled_veteran_exemptions)` | whole dollars | `ksleg.ksa79_32_121.2026` |
| `ks.k40.l6`, `l7` | Total deductions & Kansas Taxable Income | `l6 = l4 + l5`; `l7 = max(0, l3 - l6)` | whole dollars | `ksdor.k40.2025` p.2 Lines 6–7 |
| `ks.k40.l8` | Kansas tax | If `l7 <= $100,000`: Tax Table (`$0..$25 -> $0`, `$26..$50 -> $2`, `$50` bands at midpoint); if `l7 > $100,000`: Tax Computation (`5.20%` up to `$23k`/`$46k`, `5.58%` excess) | whole dollars | `ksdor.k40es.2026` p.2; `ksdor.notice26_11.2026`; `ksleg.ksa79_32_110.2026` |
| `ks.k40.l11`..`l18` | Lump sum, Credits, Total Tax Balance | `l11 = l13 = l15 = $0` (`Unsupported` if > 0, incl. Notice 26-06 Gun Storage credit); `l12 = l8`; `l14 = round_dollars(us.f2441.l11 * 50%)`; `l16 = max(0, l12 - l14)`; `l17 = min(l16, round_dollars(us.f1040.l27a * 17%))`; `l18 = max(0, l16 - l17)` | whole dollars | `ksleg.ksa79_32_205.2026`; `ksdor.notice26_06.2026`; `ksdor.ip25.2025` pp.7–8 |
| `ks.k40.l19`..`l27` | Payments & Refundable EITC | `l19 = sum("KS" wh)`, `l20 = ks.estimated_payments`, `l21 = ks.extension_payments`, `l22 = max(0, round_dollars(us.f1040.l27a * 17%) - l16)`, `l23..l26 = $0`, `l27 = l19 + l20 + l21 + l22` | whole dollars | `ksdor.k40.2025` p.2 Lines 19–27 |
| `ks.k40.l28`..`l43` | Balance due / Overpayment / Refund | `l28 = max(0, l18 - l27)`, `l32 = l28 + sum(l35..l42)` (`< $5` need not be paid), `l33 = max(0, l27 - l18)`, `l34 = min(l33, apply_to_2027)`, `l43 = max(0, l33 - l34 - sum(l35..l42))` (`< $5` not refunded) | whole dollars | `ksdor.k40.2025` p.2 Lines 28–43 |

## Conditions and edge cases

1. **No Rate Reduction Triggered (`ksdor.notice26_11.2026`, `ksleg.ksa79_32_110c.2026`):** On Oct. 15, 2026, KDOR determined FY2026 receipts (`$6,104,030,438`) were `$214,339,364` below the CPI-adjusted base (`$6,318,369,802`), so Kansas's two-bracket rates remain **`5.20%` and `5.58%`** (`$46,000` MFJ; `$23,000` Single/HoH/MFS/QSS), corroborated by `ksdor.k40es.2026`.
2. **TY2026 vs. TY2027 Legislation (`ksdor.notice26_06.2026`, `notice26_07.2026`, `notice26_08.2026`, `ksleg.ksa79_32_117.2026`):**
   - **Effective TY2026 (`Notice 26-06`):** Gun & Ammunition Storage Tax Credit (`25%` of expenditures, max `$250`, nonrefundable with carryforward) for TY2026–2028; claimed on Schedule K -> out-of-scope (`Unsupported` on `ks.k40.l15` / `ks.scope` when `ks.other_credits_claimed == true` or `ks.unsupported.*` is active).
   - **Effective TY2027 (`Notices 26-07` & `26-08`; `K.S.A. § 79-32,117(c)(xxxi)–(xxxiii)`):** Health Care Sharing Ministry payments and Portable Benefit Account subtractions apply *after Dec. 31, 2026* and do NOT apply in TY2026.
3. **Standard Deduction, Exemptions, Social Security, EITC & Schedule Continuity (`ksleg.ksa79_32_119`, `_121`, `_117`, `_205`):** All unchanged from TY2025 (`$3,605/$8,240/$4,120/$6,180` + `$850/$700`; `$18,320/$9,160` + `$2,320` HoH/dep/birth/stillborn/disabled vet; 100% SS exemption; `17%` refundable KS EITC; `50%` nonrefundable Child & Dependent Care Credit). Note OBBBA federal deductions (`Schedule 1-A`, `§ 170(p)` non-itemizer charity) are below `Form 1040 Line 11a` (FAGI) and do not enter `ks.k40.l1`. Kansas's 2-bracket schedule (`5.20% / 5.58%`) and Tax Table (`<= $100,000`) are continuous with no statutory bracket cliff (no `formal/z3/known_cliffs.toml` entry needed).
4. **`$0`-Income Readiness & `ks.scope`:** Setting `ks.residency = "full_year_resident"` at `$0` income leaves `ks.k40.l8 = $0` and zero `Error`/`Unsupported` diagnostics. `ks.scope` emits `Unsupported` for `ks.residency != "full_year_resident"`, `ks.other_state_credit_claimed == true`, `ks.local_tax_applicable == true`, KS Schedule A itemizing (`ks.k40.itemizes`, `ks.itemized_deductions > 0`, `us.spouse.itemizes_separate` -> `ks.k40.l4`), `ks.other_additions > 0` (`ks.schs.a9`), `ks.other_subtractions > 0` (`ks.schs.a26`), `ks.lump_sum_distribution_tax > 0` (`ks.k40.l11`), `ks.other_credits_claimed == true` (`ks.k40.l15`), or any active `ks.unsupported.*`.

## Worked examples (become tests)

| Scenario | Key Inputs | Expected (Python `Decimal` verified) |
|---|---|---|
| Single W-2 | Single, W-2 `$60,040` (`KS`, wh `$2,500`) | `l3 = $60,040`, `l4 = $3,605`, `l5 = $9,160`, `l7 = $47,275`, `l8 = $2,551`, `l18 = $2,551`, `l28 = $51` |
| MFJ + 2 Dependents + 17% EITC | MFJ, W-2 `$32,275` (`KS`, wh `$400`), 2 kids (ages 10 & 7), `us.f1040.l27a = $6,800` | `l4 = $8,240`, `l5 = $22,960` (`$18,320 + $4,640`), `l7 = $1,075`, `l8 = $56`, `l17 = $56`, `l18 = $0`, `l22 = $1,100` (`17% * $6,800 = $1,156 - $56`), `l27 = $1,500`, `l43 = $1,500` |
| MFJ High-Earner (`> $100k` Worksheet) | MFJ, W-2 `$228,880` (`KS`, wh `$10,500`), 1 child | `l4 = $8,240`, `l5 = $20,640`, `l7 = $200,000`, `l8 = $10,985`, `l28 = $485` |

## Changes from prior year

- **Gun & Ammunition Storage Tax Credit (`ksdor.notice26_06.2026`):** Enacted for TY2026–2028 (`25%`, max `$250`, Schedule K -> out-of-scope `Unsupported`).
- Rates (`5.20% / 5.58%` confirmed by `Notice 26-11` & `2026 K-40ES`), standard deductions, personal exemptions, and 17% EITC remain unchanged from TY2025.

## Open questions

- Final TY2026 `Form K-40` / `K-40 Instruction Booklet` / `Schedule S` PDFs have not yet been released by `KS-DOR`; verify line numbers upon release (particularly Schedule K line for Notice 26-06 credit and any Schedule S lines added in 2026).
