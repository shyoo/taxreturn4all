# Oregon Form OR-40: Full-Year Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `or.or40` (with `or.schorasc` codes 315, and `or.summary.*` adapter lines) |
| Sources | `or-dor.or40.2025`, `or-dor.or40-inst.2025`, `or-dor.pub-or17.2025`, `or-dor.sch-or-asc.2025`, `or-dor.kicker.2025` |
| Author | Worker W3b-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W3b-Stage-B-OR-WI-Verifier) |
| Scope | Partially supported (Tier 1 full-year resident core): Form OR-40 full-year residents (`or.residency = "full_year_resident"`); federal AGI starting point; TY2025 federal tax liability subtraction (`Line 10` & Table 4); Social Security 100% subtraction (`Line 11`); Oregon income tax refund subtraction (`Line 12`); U.S. government obligations interest subtraction (`Schedule OR-ASC` code `315` -> `Line 13`); Oregon standard deduction including age 65+/blind and dependent rules (`Line 17`); 2025 Tax Tables (`< $50,000`) & Tax Rate Charts S/J (`>= $50,000`) (`Line 20`); Exemption Credit with `$100k`/`$200k` AGI cliffs (`Line 25`); 2025 Oregon surplus kicker credit (`9.863%` of TY2024 liability, `Line 32`); Oregon withholding & estimated payments (`Lines 33–35`); Oregon Earned Income Credit (`Line 37`). **Explicitly unsupported (must emit `Diagnostic::unsupported`)**: `part_year_resident` / `nonresident` (`or.residency`), Metro Supportive Housing Services (SHS) / Multnomah County Preschool for All (PFA) / transit local taxes (`or.local_tax_applicable`), credit for taxes paid to another state (`or.other_state_credit_claimed`), Schedule OR-A itemized deductions (`or.or40.itemizes` / `or.or40.l16 > 0`), alternative tax methods (`20a`–`20c`), Oregon Kids Credit (`Line 38`), Schedule OR-ASC additions/other subtractions/credits, and `or.unsupported.*`. |

## Inputs

Facts this jurisdiction reads (either from federal facts/lines, shared state interview facts, or Oregon-specific facts):

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `or.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Form OR-40 Inst. (2025) pp.6–7 |
| `or.estimated_payments` | Money | 2025 Oregon estimated tax payments + 2024 refund applied | Form OR-40 (2025) p.5, lines 34–35; Inst. pp.21–22 |
| `or.other_state_credit_claimed` | Bool | Claiming credit for income taxes paid to another state (code 802 / 815) | Pub OR-17 (2025) p.100; Form OR-40 Inst. p.18 |
| `or.local_tax_applicable` | Bool | Subject to Portland Metro SHS, Multnomah PFA, TriMet/LTD transit self-employment, or OR-STI transit tax | Form OR-40 Inst. (2025) p.5 |
| `or.prior_year_tax_liability` | Money (optional) | TY2024 total Oregon personal income tax liability before credits (other than credit for taxes paid to another state), used to compute 2025 kicker | Form OR-40 Inst. (2025) pp.18–20, Line 32; `or-dor.kicker.2025` |
| `or.kicker_donate_to_school_fund` | Bool (optional) | Irrevocable election to donate entire kicker to Oregon State School Fund (Line 55) | Form OR-40 (2025) pp.5–6, lines 32, 55; Inst. p.18 |
| `or.spouse_itemizes_separately` | Bool (optional) | For MFS: whether spouse itemizes deductions on separate return (forces OR standard deduction to `$0`) | Form OR-40 Inst. (2025) p.16; Pub OR-17 p.17 |
| `or.taxpayer.severe_disability` | Bool (optional) | Taxpayer qualifies for Oregon severe disability exemption | Form OR-40 (2025) p.2, line 6a; Inst. p.13 |
| `or.spouse.severe_disability` | Bool (optional) | Spouse qualifies for Oregon severe disability exemption | Form OR-40 (2025) p.2, line 6b; Inst. p.13 |
| `or.dependents.disability_count` | Integer (optional) | Number of dependent children age <= 21 with qualifying IDEA disability | Form OR-40 (2025) p.2, line 6d; Inst. p.13 |
| `or.dependents.count` | Integer (optional) | Override for dependent count; defaults to `us.dependents.count` | Form OR-40 (2025) p.2, line 6c; Inst. p.13 |
| `or.dependents.youngest_under_3` | Bool (optional) | Whether youngest dependent is under age 3 at end of 2025 (for 12% vs 9% OR EIC; inferred from `us.person.*.dob` when absent) | Form OR-40 Inst. (2025) p.22, Table 9 |
| `or.political_contributions` | Money (optional) | Cash contributions to qualifying Oregon political candidates/parties/PACs | Form OR-40 Inst. (2025) p.18, Line 26 |
| `or.or_state_tax_refund` | Money (optional) | Oregon income tax refund included in federal `Schedule 1` line 1 (`$0` default when absent) | Form OR-40 (2025) p.3, line 12; Inst. p.15 |
| `or.itemized_deductions` | Money (optional) | Oregon itemized deductions from Schedule OR-A, line 23 (triggers `Unsupported` if > `$0`) | Form OR-40 (2025) p.3, line 16; Inst. p.16 |
| `or.unsupported.*` | Any | Escape-hatch marker for out-of-scope Oregon items (Schedule OR-A, Schedule OR-ASC additions/credits, Oregon Kids Credit, alternative tax methods, etc.) | Engine boundary convention |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | Form OR-40 (2025) p.1 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (age 65+ if born before `1961-01-02`) | Form OR-40 Inst. (2025) p.16 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Blind at end of tax year | Form OR-40 (2025) p.3, lines 17b, 17d; Inst. p.16 |
| `us.taxpayer.can_be_claimed_as_dependent` / `us.spouse.can_be_claimed_as_dependent` | Bool | Dependent status (removes regular exemption; limits standard deduction) | Form OR-40 (2025) p.2, lines 6a–6b; Inst. pp.13, 16 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`Form 1040` line 11a) | Form OR-40 (2025) p.3, line 7; Inst. p.14 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`Form 1040` line 6b) | Form OR-40 (2025) p.3, line 11; Inst. p.15 |
| `us.f1040.l22` | Money | Federal income tax liability after nonrefundable credits | Form OR-40 Inst. (2025) pp.14–15 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | Form OR-40 Inst. (2025) p.22, Line 37 |
| `us.f1040.l29`, `us.f1040.l30`, `us.f8962.l24`, `us.sch2.l1a`, `us.sch2.l8`, `us.sch2.l16`, `us.sch2.l17` | Money | Federal Tax Liability Subtraction Worksheet lines 2, 4, 6–8 | Form OR-40 Inst. (2025) pp.14–15 |
| `us.sch1.l1` | Money | State/local income tax refund included in federal income (guarded for OR portion) | Form OR-40 (2025) p.3, line 12; Inst. p.15 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations (`box3 - box12` net of amortizable bond premium if elected, matching federal `schb`) | Pub OR-17 (2025) p.77, Subtraction code 315 |
| `us.w2.*.box15`, `.box17` | Text / Money | Oregon state income tax withheld on W-2s (`box15 == "OR"`, case-insensitive) | Form OR-40 (2025) p.5, line 33 |
| `us.1099-*.box*` / `us.w2g.*.box*` | Text / Money | Oregon state income tax withheld on 1099/W-2G forms via `sum_state_1099_withholding("OR")` | Form OR-40 (2025) p.5, line 33 |

## Lines

### Exemptions (`Form OR-40` lines 6a–6e)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `or.or40.l6a` | Credits for yourself | `(0 if us.taxpayer.can_be_claimed_as_dependent else 1) + (1 if or.taxpayer.severe_disability else 0)` | integer | Form OR-40 (2025) p.2, line 6a; Inst. p.13 |
| `or.or40.l6b` | Credits for your spouse | If `mfj`: `(0 if us.spouse.can_be_claimed_as_dependent else 1) + (1 if or.spouse.severe_disability else 0)`; else `0` | integer | Form OR-40 (2025) p.2, line 6b; Inst. p.13 |
| `or.or40.l6c` | Total number of dependents | `or.dependents.count` if present else `us.dependents.count` | integer | Form OR-40 (2025) p.2, line 6c; Inst. p.13 |
| `or.or40.l6d` | Dependent children with qualifying disability | `or.dependents.disability_count` (default `0`) | integer | Form OR-40 (2025) p.2, line 6d; Inst. p.13 |
| `or.or40.l6e` | Total exemptions | `l6a + l6b + l6c + l6d` | integer | Form OR-40 (2025) p.2, line 6e; Inst. p.13 |

### Taxable Income (`Form OR-40` lines 7–19)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `or.or40.l7` | Federal adjusted gross income | `us.f1040.l11a` (rounded to whole dollars) | dollars | Form OR-40 (2025) p.3, line 7; Inst. p.14 |
| `or.or40.l8` | Total additions (Schedule OR-ASC line A5) | `$0` in Tier 1 (`Unsupported` if non-zero Schedule OR-ASC additions provided) | dollars | Form OR-40 (2025) p.3, line 8; Inst. p.14 |
| `or.or40.l9` | Income after additions | `l7 + l8` | dollars | Form OR-40 (2025) p.3, line 9 |
| `or.or40.l10` | 2025 federal tax liability subtraction | Worksheet lines 1–12: `min(max(0, (max(0, us.f1040.l22 - us.sch2.l1a) + fed_other_income_tax) - (us.f1040.l29 + us.f1040.l30 + us.f8962.l24)), Table4_cap(filing_status, l7))`. See Table 4 below. | dollars | Form OR-40 (2025) p.3, line 10; Inst. pp.14–15, Table 4 |
| `or.or40.l11` | Social Security amount on Form 1040 line 6b | `us.f1040.l6b` | dollars | Form OR-40 (2025) p.3, line 11; Inst. p.15 |
| `or.or40.l12` | Oregon income tax refund included in federal income | `or.or_state_tax_refund` if provided, else `$0` (emits `Unsupported` if `us.sch1.l1 > 0` without OR attribution) | dollars | Form OR-40 (2025) p.3, line 12; Inst. p.15 |
| `or.schorasc.b.315` | U.S. bonds and notes interest subtraction (Code 315) | $\sum$ `us.1099-int.*.box3` (net of amortizable premium when elected, consistent with `us.schb`) | dollars | Pub OR-17 (2025) p.77, Code 315; Schedule OR-ASC (2025) p.1 |
| `or.or40.l13` | Total subtractions from Schedule OR-ASC, line B7 | `or.schorasc.b.315` in Tier 1 | dollars | Form OR-40 (2025) p.3, line 13; Inst. p.15 |
| `or.or40.l14` | Total subtractions | `l10 + l11 + l12 + l13` | dollars | Form OR-40 (2025) p.3, line 14 |
| `or.or40.l15` | Income after subtractions | `l9 - l14` (may be negative, floored at `$0` when computing line 19) | dollars | Form OR-40 (2025) p.3, line 15 |
| `or.or40.l16` | Oregon itemized deductions | `or.itemized_deductions` (`$0` in Tier 1; `Unsupported` if `> 0`) | dollars | Form OR-40 (2025) p.3, line 16; Inst. p.16 |
| `or.or40.l17` | Oregon standard deduction | See Standard Deduction rules below (`$2,835` single/mfs, `$5,670` mfj/qss, `$4,560` hoh, plus `$1,200` / `$1,000` per 65+ or blind box; dependent cap if claimed on another's return; `$0` if MFS and spouse itemizes) | dollars | Form OR-40 (2025) p.3, line 17; Inst. p.16, Table 5 |
| `or.or40.l18` | Larger of line 16 or line 17 | `max(l16, l17)` | dollars | Form OR-40 (2025) p.3, line 18 |
| `or.or40.l19` | Oregon taxable income | `max(0, l15 - l18)` | dollars | Form OR-40 (2025) p.3, line 19 |

### Oregon Tax, Credits, Kicker, Payments & Refund (`Form OR-40` lines 20–53)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `or.or40.l20` | Tax | If `l19 < $50,000`: 2025 Tax Table (`$100` buckets above `$100`, initial `$20`/`$30`/`$50` buckets, Column S/J using bucket midpoint & Chart S/J whole-dollar bases `$209`, `$661` / `$418`, `$1,323`); else: Tax Rate Chart S (`single`/`mfs`) or Chart J (`mfj`/`hoh`/`qss`). See Conditions below. | dollars | Form OR-40 (2025) p.4, line 20; Inst. pp.17, 30–32; Pub OR-17 p.143 |
| `or.or40.l21` | Interest on certain installment sales | `$0` in Tier 1 (`Unsupported` if input provided) | dollars | Form OR-40 (2025) p.4, line 21 |
| `or.or40.l22` | Total tax recaptures (Schedule OR-ASC line C5) | `$0` in Tier 1 (`Unsupported` if input provided) | dollars | Form OR-40 (2025) p.4, line 22 |
| `or.or40.l23` | Total additions to tax | `l21 + l22` | dollars | Form OR-40 (2025) p.4, line 23 |
| `or.or40.l24` | Total tax before credits | `l20 + l23` | dollars | Form OR-40 (2025) p.4, line 24 |
| `or.or40.l25` | Exemption credit | Worksheet lines 1–5: regular/dependent exemptions (`$256` each) if `l7 <= $100,000` (`single`/`mfs`) or `<= $200,000` (`mfj`/`hoh`/`qss`), else `0`; plus disability exemptions (`$256` each) if `l7 <= $100,000` regardless of status, else `0`. | dollars | Form OR-40 (2025) p.4, line 25; Inst. p.18; Pub OR-17 p.143 |
| `or.or40.l26` | Political contribution credit | If `l7 <= $75,000` (`$150,000` if `mfj`): `min(or.political_contributions, $50 or $100 if mfj)`; else `$0` | dollars | Form OR-40 (2025) p.4, line 26; Inst. p.18 |
| `or.or40.l27` | Total standard credits (Schedule OR-ASC line D16) | `$0` in Tier 1 (`Unsupported` if `or.other_state_credit_claimed`) | dollars | Form OR-40 (2025) p.4, line 27 |
| `or.or40.l28` | Total standard credits | `l25 + l26 + l27` | dollars | Form OR-40 (2025) p.4, line 28 |
| `or.or40.l29` | Tax minus standard credits | `max(0, l24 - l28)` | dollars | Form OR-40 (2025) p.4, line 29 |
| `or.or40.l30` | Carryforward credits used (Schedule OR-ASC line E9) | `$0` in Tier 1 | dollars | Form OR-40 (2025) p.4, line 30 |
| `or.or40.l31` | Tax after standard and carryforward credits | `max(0, l29 - l30)` | dollars | Form OR-40 (2025) p.4, line 31 |
| `or.or40.l32` | Oregon surplus (kicker) | If `or.kicker_donate_to_school_fund` is true: `$0` (and `l55b = round(or.prior_year_tax_liability * 9.863%)`); else: `round(or.prior_year_tax_liability * 9.863%)` | dollars | Form OR-40 (2025) p.5, line 32; Inst. pp.18–20; `or-dor.kicker.2025` |
| `or.or40.l33` | Oregon income tax withheld | `sum_state_w2_withholding("OR") + sum_state_1099_withholding("OR")` | dollars | Form OR-40 (2025) p.5, line 33 |
| `or.or40.l34` + `l35` | Prior-year refund applied & 2025 estimated tax payments | `or.estimated_payments` | dollars | Form OR-40 (2025) p.5, lines 34–35; Inst. pp.21–22 |
| `or.or40.l37` | Oregon Earned Income Credit | `round(us.f1040.l27a * (12% if youngest dependent < age 3 at end of 2025 else 9%))` (requires valid federal EITC; `0` if `us.f1040.l27a == 0`) | dollars | Form OR-40 (2025) p.5, line 37; Inst. p.22, Table 9 |
| `or.or40.l40` | Total payments and refundable credits | `l32 + l33 + or.estimated_payments + l37 + l38 + l39` (`l38 = l39 = $0` in Tier 1; `Unsupported` if Oregon Kids Credit potentially applies) | dollars | Form OR-40 (2025) p.5, line 40 |
| `or.or40.l41` | Overpayment of tax | `max(0, l40 - l31)` | dollars | Form OR-40 (2025) p.5, line 41 |
| `or.or40.l42` | Net tax (amount owed before penalties) | `max(0, l31 - l40)` | dollars | Form OR-40 (2025) p.5, line 42 |

### Summary Adapter Lines (`or.summary.*`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `or.summary.agi` | Oregon starting AGI / income after subtractions | `or.or40.l7` (Federal AGI starting point; note `or.or40.l15` is Income after subtractions) | dollars | Form OR-40 (2025) p.3, line 7 |
| `or.summary.taxable_income` | Oregon taxable income | `or.or40.l19` | dollars | Form OR-40 (2025) p.3, line 19 |
| `or.summary.total_tax` | Oregon total tax after nonrefundable credits | `or.or40.l31` | dollars | Form OR-40 (2025) p.4, line 31 |
| `or.summary.refund_or_owed` | Oregon refund (+) or amount owed (-) | `or.or40.l40 - or.or40.l31` (equivalently `l41 - l42`) | dollars | Form OR-40 (2025) p.5, lines 40–42 |

## Conditions and edge cases

1. **Table 4 — 2025 Federal Tax Liability Subtraction AGI Phaseout (`Form OR-40` line 10, Inst. p.15):**
   - `single`: `< $125,000` -> `$8,500`; `$125,000–<$130,000` -> `$6,800`; `$130,000–<$135,000` -> `$5,100`; `$135,000–<$140,000` -> `$3,400`; `$140,000–<$145,000` -> `$1,700`; `>= $145,000` -> `$0`.
   - `mfs`: `< $125,000` -> `$4,250`; `$125,000–<$130,000` -> `$3,400`; `$130,000–<$135,000` -> `$2,550`; `$135,000–<$140,000` -> `$1,700`; `$140,000–<$145,000` -> `$850`; `>= $145,000` -> `$0`.
   - `mfj` / `hoh` / `qss`: `< $250,000` -> `$8,500`; `$250,000–<$260,000` -> `$6,800`; `$260,000–<$270,000` -> `$5,100`; `$270,000–<$280,000` -> `$3,400`; `$280,000–<$290,000` -> `$1,700`; `>= $290,000` -> `$0`.
   - Worksheet excludes self-employment tax, Social Security/Medicare tax on tips, household employment taxes, and penalties/interest (Inst. p.14). If federal Form 1040-NR was filed, or if prior-year federal tax was paid/refunded in 2025, emit `Diagnostic::unsupported`.

2. **Oregon Standard Deduction (`Form OR-40` line 17, Inst. p.16):**
   - Basic: `$2,835` (`single`, `mfs`), `$5,670` (`mfj`, `qss`), `$4,560` (`hoh`).
   - Age 65+ (born before `1961-01-02`) or blind boxes (`17a`–`17d`): add `$1,200` per box checked for `single` or `hoh`; add `$1,000` per box checked for `mfj`, `mfs`, or `qss`.
   - Dependent standard deduction: if `us.taxpayer.can_be_claimed_as_dependent` is true (and unmarried), basic portion is `min($2,835, max($1,350, earned_income + $450))`, plus any `$1,200` age 65+/blind additions.
   - MFS itemization rule: `$0` if `or.spouse_itemizes_separately` is true.

3. **Oregon Tax Tables (`< $50,000`) & Tax Rate Charts (`>= $50,000`) (`Form OR-40` line 20, Inst. pp.17, 30–32; Pub OR-17 p.143):**
   - Four marginal brackets: `4.75%`, `6.75%`, `8.75%`, `9.9%`.
   - Chart S (`single`, `mfs`): `4.75%` first `$4,400`; `6.75%` `$4,401–$11,100`; `8.75%` `$11,101–$125,000` (`$4,065 + 8.75%` over `$50,000`); `9.9%` over `$125,000` (`$10,627 + 9.9%` over `$125,000`).
   - Chart J (`mfj`, `hoh`, `qss`): `4.75%` first `$8,800`; `6.75%` `$8,801–$22,200`; `8.75%` `$22,201–$250,000` (`$3,756 + 8.75%` over `$50,000`); `9.9%` over `$250,000` (`$21,256 + 9.9%` over `$250,000`).
   - **Printed-base rounding note**: In `or-dor.or40-inst.2025.pdf` pp.30–32, OR DOR rounds each bracket's cumulative base to whole dollars (`$209` and `$661` for S; `$418` and `$1,323` for J). This produces `$0` difference on Chart S (`$4,065`) vs exact (`$661.25 + 38,900*0.0875 = $4,065.00`), `$0.50` difference at `$125,000` S (`$10,627` printed vs `$10,627.50` exact), and `$1.00` difference on Chart J (`$3,756` printed vs `$3,755.00` exact at `$50,000`; `$21,256` vs `$21,255.00` at `$250,000`). All 502 rows of the 2025 OR Tax Table match the rounded-base midpoint formula with 0 mismatches.

4. **Exemption Credit Cliffs (`Form OR-40` line 25, Inst. p.18; Pub OR-17 p.143):**
   - `$256` per exemption, with a **hard cliff** (not a gradual phaseout):
     - Regular & dependent exemptions (`6a` regular, `6b` regular, `6c`): `$0` if federal AGI (`line 7`) `> $100,000` (`single`/`mfs`) or `> $200,000` (`mfj`/`hoh`/`qss`).
     - Severe disability & child with qualifying disability (`6a`/`6b` severe disability, `6d`): `$0` if federal AGI (`line 7`) `> $100,000` regardless of filing status.

5. **2025 Oregon Surplus "Kicker" Credit (`Form OR-40` line 32, Inst. pp.18–20; `or-dor.kicker.2025`):**
   - Odd tax years only (no kicker in even years). For TY2025, certified kicker percentage is **`9.863%`** (`0.09863`) of TY2024 total Oregon personal income tax liability before credits (other than credit for taxes paid to another state).
   - Treated as a refundable payment/credit on `line 32`, unless taxpayer irrevocably elects to donate 100% of the kicker to the Oregon State School Fund (`line 55`).
   - If filing/marital status changed between 2024 and 2025 (requiring prorated/combined Worksheet Parts B/C on Inst. pp.19–20), emit `Diagnostic::unsupported` unless the pre-prorated prior-year liability is supplied.

6. **Explicit `Unsupported` Boundaries (never silent wrong answers):**
   - `or.residency != "full_year_resident"`: `part_year_resident` (Form OR-40-P) and `nonresident` (Form OR-40-N) -> emit `Diagnostic::unsupported` (`or.residency`).
   - `or.local_tax_applicable == true`: Portland Metro Supportive Housing Services (SHS) 1% income tax, Multnomah County Preschool for All (PFA) 1.5%/3% income tax, TriMet/LTD transit self-employment tax, or Oregon Statewide Transit Tax (`Form OR-STI`) -> emit `Diagnostic::unsupported` (`or.local_tax_applicable`).
   - `or.other_state_credit_claimed == true`: Credit for income taxes paid to another state (`Schedule OR-ASC` code `802`/`815`) -> emit `Diagnostic::unsupported` (`or.other_state_credit_claimed`).
   - Itemized deductions (`or.itemized_deductions > 0`), Oregon Kids Credit eligibility (qualifying child <= age 5 with income `< $31,550`), Schedule OR-ASC additions/other subtractions/credits, or `or.unsupported.*` -> emit `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/or/or-single-w2.toml` | Single OR full-year resident, W-2 `$65,000` (`OR`, withheld `$4,500`), no kicker | `us.f1040.l22 = 5755`, `or.or40.l10 = 5755`, `or.or40.l15 = 59245`, `or.or40.l17 = 2835`, `or.or40.l19 = 56410`, `or.or40.l20 = 4626`, `or.or40.l25 = 256`, `or.or40.l31 = 4370`, `or.or40.l41 = 130` |
| `fixtures/states/2025/or/or-mfj-dependents-kicker.toml` | MFJ OR full-year residents + 2 child dependents, W-2 `$140,000` (`OR`, withheld `$7,000`), TY2024 OR tax `$6,000` (`9.863%` kicker = `$592`) | `us.f1040.l22 = 9298`, `or.or40.l10 = 8500`, `or.or40.l15 = 131500`, `or.or40.l17 = 5670`, `or.or40.l19 = 125830`, `or.or40.l20 = 10391` (Chart J), `or.or40.l25 = 1024`, `or.or40.l31 = 9367`, `or.or40.l32 = 592`, `or.or40.l40 = 7592`, `or.or40.l42 = 1775` |
| `fixtures/states/2025/or/or-senior-ss-retirement.toml` | Single senior (age 67, born `1958-04-10`), `SSA-1099` `$24,000`, `1099-R` pension `$35,800` (`OR`, withheld `$2,200`) | `us.f1040.l6b = 16230`, `us.f1040.l11a = 52030`, `us.f1040.l22 = 3155`, `or.or40.l10 = 3155`, `or.or40.l11 = 16230`, `or.or40.l15 = 32645`, `or.or40.l17 = 4035`, `or.or40.l19 = 28610`, `or.or40.l20 = 2197`, `or.or40.l25 = 256`, `or.or40.l31 = 1941`, `or.or40.l41 = 259` |
| `fixtures/states/2025/or/or-investor-cg-treasury.toml` | Single OR resident, W-2 `$80,000` (`OR`, withheld `$6,000`), LTCG `$20,000`, US Treasury interest `$5,000` (`1099-int` `box3 = 5000`) | `us.f1040.l11a = 105000`, `us.f1040.l22 = 13155`, `or.or40.l10 = 8500`, `or.or40.l13 = 5000`, `or.or40.l15 = 91500`, `or.or40.l17 = 2835`, `or.or40.l19 = 88665`, `or.or40.l20 = 7448`, `or.or40.l25 = 0`, `or.or40.l31 = 7448`, `or.or40.l42 = 1448` |
| `fixtures/states/2025/or/or-high-earner-boundary.toml` | MFJ OR residents, W-2 `$350,000` (`OR`, withheld `$25,000`), `or.local_tax_applicable = true` (Multnomah County / Portland Metro) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["or.local_tax_applicable"]`); Tier 1 does not compute Metro SHS / Multnomah PFA |

## Changes from prior year

Per `Pub OR-17 (2025) p.143` and `Form OR-40 Instructions (2025) p.18`:
- **2025 Surplus Kicker (`9.863%`):** Activated for TY2025 (no kicker in TY2024, an even tax year).
- **Indexed Bracket Thresholds:** Single/MFS `4.75%` top increased `$4,300 -> $4,400`, `6.75%` top `$10,750 -> $11,100`; MFJ/HOH/QSS `4.75%` top `$8,600 -> $8,800`, `6.75%` top `$21,500 -> $22,200` (`$125,000`/`$250,000` `9.9%` thresholds unchanged).
- **Standard Deduction:** Single/MFS `$2,745 -> $2,835`; MFJ/QSS `$5,495 -> $5,670`; HOH `$4,420 -> $4,560`; Dependent min `$1,300 -> $1,350`.
- **Federal Tax Subtraction Cap:** Increased from `$8,250` (`$4,125` MFS) to **`$8,500`** (`$4,250` MFS).
- **Exemption Credit:** Increased from `$249` to **`$256`** per exemption.
- **Oregon Kids Credit:** Maximum per qualifying child increased to `$1,050`, phaseout range `$26,550–$31,550`.

## Open questions

- **Chart J `$1` printed-base rounding (`or.or40.l20`):** In `crates/t4a-states-2025/params/or.toml`, `[tax_brackets]` omits `base` so `formal/z3/verify_brackets.py` verifies exact statutory bracket continuity without adding an entry to `formal/z3/known_cliffs.toml`. During Stage B implementation, `or.or40.l20` should follow the printed Form OR-40 Tax Tables (`< $50,000`) and Chart S/J formulas (`>= $50,000`, using OR DOR's printed rounded bracket bases `$209, $661, $10,627` for S and `$418, $1,323, $21,256` for J) as documented in `or-dor.or40-inst.2025.pdf` pp.30–32 (`0` mismatches across all 502 Tax Table rows).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `or.residency = "full_year_resident"` defaults all optional Tier 1 Oregon facts (`or.estimated_payments = $0`, `or.other_state_credit_claimed = false`, `or.local_tax_applicable = false`, `or.prior_year_tax_liability = $0`, `or.kicker_donate_to_school_fund = false`, `or.spouse_itemizes_separately = false`, `or.taxpayer.severe_disability = false`, `or.spouse.severe_disability = false`, `or.dependents.disability_count = 0`, `or.political_contributions = $0`, `or.or_state_tax_refund = $0`, `or.itemized_deductions = $0`) cleanly, producing `or.or40.l31 = $0`, `or.or40.l32 = $0`, `or.summary.total_tax = $0`, and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** Across the 20-point W-2 wage sweep (`$0..$1,000,000`, Single & MFJ), federal tax liability (`us.f1040.l22`) increases monotonically at `< 37%` marginal rate (`<= 24%` below `$125,000`), so `or.or40.l15 = l7 - l10` increases monotonically; Table 4 step-downs (`$8,500 -> $6,800 -> ... -> $0` across `$125k–$145k` Single / `$250k–$290k` MFJ) and the `$256` exemption credit cliff (`$100k` Single / `$200k` MFJ) only *reduce* subtractions/credits and therefore strictly *increase* Oregon tax. All 502 rows of the 2025 Tax Table (`< $50,000`) are non-decreasing (`$4,060 -> $4,065` S and `$3,751 -> $3,756` J at `$50,000`), and `params/or.toml` `[tax_brackets]` passes Z3 continuity and monotonicity proofs across `$0..$1B`. Note: if Chart S uses the printed `$10,627` base above `$125,000` TI, `round($4,065 + 8.75% * $75,000) = $10,628` at `$125,000` vs `$10,627` at `$125,001` (`$1` printed-base rounding anomaly, outside the 20-point W-2 sweep).
- **Check 8 (`or.scope` export refusal readiness):** `or.scope` reads `or.residency` (`!= "full_year_resident"`), `or.local_tax_applicable`, `or.other_state_credit_claimed`, `or.itemized_deductions > $0`, `or.unsupported.*`, and computed out-of-scope triggers (non-zero Schedule OR-ASC additions/credits, `us.sch1.l1 > $0` without OR attribution, Oregon Kids Credit eligibility, marital-status-change kicker proration), emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W3b-Stage-B-OR-WI-Verifier against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter or-2025.toml`: 5/5 OR sources SHA-256 verified (`or-dor.or40.2025`, `or-dor.or40-inst.2025`, `or-dor.pub-or17.2025`, `or-dor.sch-or-asc.2025`, `or-dor.kicker.2025`).
- `or-dor.or40.2025.pdf` (pp.1–8), `or-dor.or40-inst.2025.pdf` (pp.5–7, 13–23, 30–32), `or-dor.pub-or17.2025.pdf` (pp.77, 100, 105, 143), `or-dor.sch-or-asc.2025.pdf` (pp.1–3), and `or-dor.kicker.2025.html`:
  - Confirmed `4.75%/6.75%/8.75%/9.9%` brackets (`$4,400/$11,100/$125,000` Single/MFS; `$8,800/$22,200/$250,000` MFJ/HOH/QSS), `< $50,000` 2025 Tax Tables (all `502` rows `0–20` .. `49,900–50,000` verified consecutive and non-decreasing with `0` mismatches against printed rounded bases `$209, $661` S / `$418, $1,323` J vs `236` mismatches with unrounded bases), and Chart S (`$4,065` / `$10,627`) & Chart J (`$3,756` / `$21,256`) formulas (`>= $50,000`).
  - Confirmed Table 4 Federal Tax Liability Subtraction (`$8,500` cap / `$4,250` MFS and AGI tier steps), `$2,835/$5,670/$4,560` standard deduction (`+$1,200`/`+$1,000` 65+/blind, `$1,350` / `earned + $450` dependent cap, `$0` MFS if spouse itemizes), `$256` exemption credit with `$100,000`/`$200,000` AGI cliffs, Political Contribution Credit (`$50`/`$100` MFJ at AGI `<= $75k`/`$150k`), `9.863%` 2025 Surplus Kicker (`Line 32` / `Line 55a–55b` State School Fund election), OR EIC (`12%` child `< 3` / `9%` other), Oregon Kids Credit (`$1,050` max, `$26,550–$31,550` phaseout), and local transit/SHS/PFA/other-state-credit boundaries.
- `crates/t4a-states-2025/params/or.toml` & `fixtures/states/2025/or/*.toml`: verified Python `tomllib` parse across all TOML files, Z3 `[tax_brackets]` proofs (0 failures), federal-only `t4a check` across all 5 OR fixtures (`0` failures, 100% exact `us.*` matches), and independent table/formula verification of all OR fixture expectations and `expected_unsupported` boundaries.
