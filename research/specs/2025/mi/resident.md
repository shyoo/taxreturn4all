# Form MI-1040: Michigan Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `mi1040` (with Schedule 1, Schedule W, and Form 4884) |
| Sources | `mi-treasury.mi1040.2025`, `mi-treasury.mi1040-book.2025`, `mi-treasury.schedule1.2025`, `mi-treasury.schedule1-instr.2025`, `mi-treasury.schedulew.2025`, `mi-treasury.f4884.2025`, `mi-treasury.f4884-instr.2025`, `mi-leg.mcl206-51.2025`, `mi-leg.mcl206-30.2025` |
| Author | Worker W2b-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2b-B2) |
| Scope | **Tier 1 supported:** Full-year Michigan resident filing Form MI-1040 (`mi.residency = full_year_resident`), starting from Federal AGI (`us.f1040.l11b` / `l11a`), personal exemptions (`$5,800` per filer + dependent; `$1,500` dependent-filer exemption on Line 9e; optional special disability `$3,400`, disabled veteran `$500`, stillbirth `$5,800`), Schedule 1 core subtractions for U.S. government obligations (Line 10) and taxable Social Security benefits / active-duty military pay (Line 14), Form 4884 retirement/pension subtractions & Worksheet 2 Michigan Standard Deduction (Schedule 1 Lines 25–28, including TY2025 75% Lowering MI Costs Act phase-in `$49,423` / `$98,846` for 1946–1966 birth cohorts), flat **4.25%** tax rate (Line 17), Michigan Earned Income Tax Credit (`30%` of Federal EIC, Line 28b), Schedule W Michigan withholding (Line 31), and estimated/extension/2024-credit-forward payments (Line 32). **Explicitly `Unsupported` boundaries:** Nonresident and part-year resident returns (Schedule NR, `mi.residency != full_year_resident`); Michigan City Income Taxes including City of Detroit (`mi.local_tax_applicable = true`, separate city forms); Homestead Property Tax Credit (`MI-1040CR` / `MI-1040CR-2`, Line 26), Farmland Preservation Tax Credit (`MI-1040CR-5`, Line 27), and Home Heating Credit (`MI-1040CR-7`); Credit for Income Tax Imposed by Government Units Outside Michigan (Line 18, `mi.other_state_credit_claimed`); Historic Preservation Credit (Lines 19, 29); Organ Donation Credit (Line 20); Flow-Through Entity Tax Credit (Line 30); Voluntary Contributions (Form 4642, Line 22); First-Time Home Buyer Penalty (Form 5792, Line 23); Use Tax (Worksheet 1, Line 24); specialized Schedule 1 additions (`Lines 1–8` including SE tax deduction addback, non-MI municipal bonds, PA 24 of 2025 IRC decoupling, MI-1040D/MI-4797); and specialized Schedule 1 subtractions (`Lines 11–13`, `15–23`, `30`) or `mi.unsupported.*` marker keys. |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `id.taxpayer.name.*`, `id.taxpayer.ssn` | Identity | Filer name and 9-digit SSN (Lines 1–2) | MI-1040 p.1; MI-1040-Book p.10 |
| `id.spouse.name.*`, `id.spouse.ssn` | Identity | Spouse name and 9-digit SSN (Line 3, joint or MFS) | MI-1040 p.1; MI-1040-Book p.10 |
| `id.taxpayer.street`, `city`, `state`, `zip`, `school_district` | Identity | Home address and 5-digit school district code (Line 4) | MI-1040 p.1 |

### Federal Computation & Source Document Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (**Note:** Federal `hoh` and `qss` must file MI-1040 as `single`) | MI-1040 p.1 Line 7; MI-1040-Book p.10 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (birth-year cohort for Form 4884 / Schedule 1 Lines 24–28) | Sch 1 p.2; Form 4884 p.1 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | If true, enter `0` on MI-1040 Line 9a and `$1,500` on Line 9e | MI-1040 p.1 Line 9 NOTE; MI-1040-Book p.10 |
| `us.dependents.count` | Integer (derived federal node) | Number of qualifying children and qualifying relatives claimed as dependents | MI-1040-Book p.10, Line 9a |
| `us.f1040.l11b` / `us.f1040.l11a` | Money (derived federal node) | Federal Adjusted Gross Income (MI-1040 Line 10) | MI-1040 p.1 Line 10; MI-1040-Book p.10 |
| `us.f1040.l6b` | Money (derived federal node) | Taxable Social Security benefits included in AGI (Sch 1 Line 14) | Sch 1 p.1 Line 14; Sch 1 Instr p.14 |
| `us.f1040.l2b`, `l3b`, `l7a` | Money (derived federal node) | Interest, dividends, capital gains (Sch 1 Line 28 senior investment deduction if born < 1946) | Sch 1 Instr p.17 |
| `us.f1040.l27a` | Money (derived federal node) | Federal Earned Income Credit (MI-1040 Line 28a) | MI-1040 p.2 Line 28; MI-1040-Book p.11 |
| `us.1099-int.*.box3` | Money | Income from U.S. government obligations included in AGI (Sch 1 Line 10) | Sch 1 p.1 Line 10; Sch 1 Instr p.14 |
| `us.1099-r.*.{owner,box2a,box7}` | Money | Qualifying pension/IRA distributions included in AGI (Form 4884 Line 8) | Form 4884 p.1; Form 4884 Instr pp.19–21 |
| `us.w2.*.box15`, `us.w2.*.box17` | String/Money | Employer state (`"MI"`) and Michigan income tax withheld (Schedule W -> Line 31) | MI-1040 p.2 Line 31; Schedule W |
| `us.1099-*.state` / withholding | String/Money | 1099/W-2G Michigan income tax withheld (`"MI"`) | MI-1040 p.2 Line 31; Schedule W |

### State Interview & Supplemental Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mi.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | `register_tier1_resident_interview`; MI-1040 Line 8 |
| `mi.estimated_payments` | Money | Estimated tax, Form 4 extension, and 2024 credit forward (Line 32) | MI-1040 p.2 Line 32; MI-1040-Book p.12 |
| `mi.other_state_credit_claimed` | Boolean | True if claiming credit for tax imposed outside Michigan (Line 18) | `register_tier1_resident_interview`; MI-1040 Line 18 |
| `mi.local_tax_applicable` | Boolean | True if taxpayer is subject to a Michigan City Income Tax (e.g., Detroit) | `register_tier1_resident_interview`; MI-1040-Book p.2, p.5 |
| `mi.special_exemption_count` | Integer | Count of individuals eligible for special disability exemption (`$3,400`, Line 9b) | MI-1040 p.1 Line 9b; MI-1040-Book p.10 |
| `mi.disabled_veteran_count` | Integer | Count of qualified disabled veterans (`$500`, Line 9c) | MI-1040 p.1 Line 9c; MI-1040-Book p.10 |
| `mi.stillbirth_cert_count` | Integer | Count of MDHHS Certificates of Stillbirth (`$5,800`, Line 9d) | MI-1040 p.1 Line 9d; MI-1040-Book p.10 |
| `mi.retirement.public_benefits` | Money | Qualifying federal civil service / MI state & local public retirement benefits on Form 4884 | Form 4884 Instr p.19 |
| `mi.retirement.ssa_exempt_filer`, `_spouse` | Boolean | Received retirement benefits from SSA-exempt governmental employment | Sch 1 Lines 24C, 24G |
| `mi.retirement.retired_by_2013_filer`, `_spouse` | Boolean | Retired as of Jan. 1, 2013 and born after 1952 (with SSA-exempt benefits) | Sch 1 Lines 24D, 24H |
| `mi.retirement.police_fire_corrections` | Boolean | Qualified fire, police, or county corrections retiree (Form 4884 Line 6a) | Form 4884 p.1 Line 6a; Form 4884 Instr p.19 |
| `mi.unsupported.*` | Any | Explicit trigger keys for out-of-scope credits/schedules (e.g., `mi.unsupported.homestead_cr`) | Engine scope boundary |

## Lines

### Schedule 1 — Additions and Subtractions (`mi.sch1.*`) & Form 4884 (`mi.f4884.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mi.sch1.l9` | Total additions | $\Sigma$ Schedule 1 Lines 1–8 (`$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | Schedule 1 p.1 Line 9; Sch 1 Instr p.13 |
| `mi.sch1.l10` | Income from U.S. government obligations | $\Sigma$ `us.1099-int.*.box3` included in AGI | whole dollars | Schedule 1 p.1 Line 10; Sch 1 Instr p.14 |
| `mi.sch1.l14` | Taxable Social Security benefits or active-duty military pay | `us.f1040.l6b` (plus active-duty military pay if applicable) | whole dollars | Schedule 1 p.1 Line 14; Sch 1 Instr p.14 |
| `mi.sch1.l25` | Tier 2 Michigan Standard Deduction | Worksheet 2 Line 7 if key person born `1946-01-01`..`1952-12-31` (or `1953-01-01`..`1959-01-01` with SSA-exempt retired by 2013-01-01), age $\ge 67$, and elected as most beneficial over Form 4884 | whole dollars | Schedule 1 p.2 Line 25; Form 4884 Instr p.18 |
| `mi.sch1.l26` | Tier 3 Michigan Standard Deduction | Worksheet 2 Line 11 if key person born `1953-01-01`..`1959-01-01`, age $\ge 67$, not Tier 2, and elected as most beneficial over Form 4884 | whole dollars | Schedule 1 p.2 Line 26; Form 4884 Instr p.18 |
| `mi.f4884.l16` | Form 4884 Section A Retirement Subtraction | Qualifying public benefits + private benefits up to remaining `$65,897` (single/MFS) or `$131,794` (MFJ) cap (born $< 1946$ or police/fire/corrections) | whole dollars | Form 4884 p.2 Lines 9–16; Form 4884 Instr p.21 |
| `mi.f4884.l17` | Form 4884 Section B Retirement Subtraction | Worksheet 3.1 (max `$20,000` single / `$40,000` MFJ, plus `$15,000`/`$30,000` SSA-exempt add-ons) | whole dollars | Form 4884 p.2 Line 17; Form 4884 Instr pp.21, 24 |
| `mi.f4884.l18` | Form 4884 Section C Retirement Subtraction | Worksheet 3.2 (up to `$15,000` / `$30,000` for SSA-exempt age 62+, born `1959-01-02`..`1964-01-01`) | whole dollars | Form 4884 p.2 Line 18; Form 4884 Instr pp.22, 24 |
| `mi.f4884.l19` | Form 4884 Section D Retirement Subtraction (2025 75% Phase-In) | Worksheet 3.3: $\min(\text{qualifying retirement benefits}, 75\% \times (\$65,897 \text{ or } \$131,794 \text{ less military/RR}))$, rounded (`$49,423` single/MFS; `$98,846` MFJ) for key person born `1946-01-01`..`1966-12-31` | whole dollars | Form 4884 p.2 Line 19; Form 4884 Instr pp.22, 25; MCL 206.30(9)(c) |
| `mi.sch1.l27` | Retirement/Pension benefits subtraction | Selected most beneficial Form 4884 line (`l16`, `l17`, `l18`, or `l19`), mutually exclusive with Lines 25/26 | whole dollars | Schedule 1 p.2 Line 27; Form 4884 Instr pp.22–23 |
| `mi.sch1.l28` | Dividend/interest/capital gains deduction (born prior to 1946) | $\min(\text{interest+dividends+cap gains in AGI}, \max(0, (\$14,688 \text{ or } \$29,376) - \text{l11} - \text{l27} - \text{Sch 1 l23 federal elderly/disabled}))$ | whole dollars | Schedule 1 p.2 Line 28; Sch 1 Instr p.17 |
| `mi.sch1.l31` | Total Subtractions | `l10 + l14 + l25 + l26 + l27 + l28` (plus other lines `$0` in Tier 1) | whole dollars | Schedule 1 p.2 Line 31 |

### Form MI-1040 Main Return (`mi.mi1040.*`) & Summary (`mi.summary.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mi.mi1040.l7` | 2025 Filing Status | `single` if federal is `single`, `hoh`, or `qss`; `mfj` if `mfj`; `mfs` if `mfs` | enum | MI-1040 p.1 Line 7; MI-1040-Book p.10 |
| `mi.mi1040.l9a` | Personal exemptions | If `us.taxpayer.can_be_claimed_as_dependent`: `$0`; else `(1 + (mfj ? 1 : 0) + us.dependents.count) * $5,800` | whole dollars | MI-1040 p.1 Line 9a; MI-1040-Book p.10; MCL 206.30(2) |
| `mi.mi1040.l9b` | Special exemptions (deaf, blind, certain disabilities) | `mi.special_exemption_count * $3,400` | whole dollars | MI-1040 p.1 Line 9b; MI-1040-Book p.10 |
| `mi.mi1040.l9c` | Qualified disabled veterans | `mi.disabled_veteran_count * $500` | whole dollars | MI-1040 p.1 Line 9c; MI-1040-Book p.10 |
| `mi.mi1040.l9d` | Certificates of Stillbirth | `mi.stillbirth_cert_count * $5,800` | whole dollars | MI-1040 p.1 Line 9d; MI-1040-Book p.10 |
| `mi.mi1040.l9e` | Claimed as dependent | `$1,500` if `us.taxpayer.can_be_claimed_as_dependent`, else `$0` | whole dollars | MI-1040 p.1 Line 9e; MI-1040-Book p.10; MCL 206.30(4) |
| `mi.mi1040.l9f` | Total exemption allowance | `l9a + l9b + l9c + l9d + l9e` | whole dollars | MI-1040 p.1 Line 9f |
| `mi.mi1040.l10` | Adjusted Gross Income from U.S. Form 1040 | `us.f1040.l11b` (fallback `us.f1040.l11a`) | whole dollars | MI-1040 p.1 Line 10; MI-1040-Book p.10 |
| `mi.mi1040.l11` | Additions from Schedule 1, line 9 | `mi.sch1.l9` | whole dollars | MI-1040 p.1 Line 11 |
| `mi.mi1040.l12` | Total | `l10 + l11` | whole dollars | MI-1040 p.1 Line 12 |
| `mi.mi1040.l13` | Subtractions from Schedule 1, line 31 | `mi.sch1.l31` | whole dollars | MI-1040 p.1 Line 13 |
| `mi.mi1040.l14` | Income subject to tax | `max(0, l12 - l13)` | whole dollars | MI-1040 p.1 Line 14 |
| `mi.mi1040.l15` | Exemption allowance | `mi.mi1040.l9f` (full-year resident) | whole dollars | MI-1040 p.1 Line 15 |
| `mi.mi1040.l16` | Taxable income | `max(0, l14 - l15)` | whole dollars | MI-1040 p.1 Line 16 |
| `mi.mi1040.l17` | Tax | `eval_flat_tax(l16, 4.25%).round_dollars()` (`l16 * 0.0425` rounded to whole dollars) | whole dollars | MI-1040 p.1 Line 17; MI-1040-Book p.10; MCL 206.51 |
| `mi.mi1040.l21` | Income Tax after nonrefundable credits | `max(0, l17 - (l18b + l19b + l20b))` (`= l17` in Tier 1) | whole dollars | MI-1040 p.2 Line 21 |
| `mi.mi1040.l25` | Total Tax Liability | `l21 + l22 + l23 + l24` (`= l21` in Tier 1) | whole dollars | MI-1040 p.2 Line 25 |
| `mi.mi1040.l28a` | Federal Earned Income Tax Credit | `us.f1040.l27a` | whole dollars | MI-1040 p.2 Line 28a; MI-1040-Book p.11 |
| `mi.mi1040.l28b` | Michigan Earned Income Tax Credit | `(l28a * 0.30).round_dollars()` (`30%` of Federal EIC) | whole dollars | MI-1040 p.2 Line 28b; MI-1040-Book p.11 |
| `mi.mi1040.l31` | Michigan tax withheld (Schedule W) | $\Sigma$ W-2 Box 17 + 1099/W-2G withholding where state = `"MI"`, rounded | whole dollars | MI-1040 p.2 Line 31; MI-1040-Book p.12 |
| `mi.mi1040.l32` | Estimated tax, extension, & 2024 credit forward | `mi.estimated_payments` | whole dollars | MI-1040 p.2 Line 32; MI-1040-Book p.12 |
| `mi.mi1040.l34` | Total refundable credits and payments | `l26 + l27 + l28b + l29 + l30 + l31 + l32 + l33c` (`= l28b + l31 + l32` in Tier 1) | whole dollars | MI-1040 p.2 Line 34 |
| `mi.mi1040.l36` | You Owe | `max(0, l25 - l34)` (no payment required if `< $1` per MI-1040-Book p.12) | whole dollars | MI-1040 p.3 Line 36; MI-1040-Book p.12 |
| `mi.mi1040.l37` | Overpayment | `max(0, l34 - l25)` | whole dollars | MI-1040 p.3 Line 37 |
| `mi.mi1040.l39` | Refund | `max(0, l37 - l38)` (amounts `< $1` not refunded per MI-1040-Book p.12) | whole dollars | MI-1040 p.3 Line 39; MI-1040-Book p.12 |
| `mi.summary.agi` | Michigan AGI summary | `mi.mi1040.l10` | whole dollars | MI-1040 Line 10 |
| `mi.summary.total_tax` | Michigan Total Tax summary | `mi.mi1040.l25` | whole dollars | MI-1040 Line 25 |
| `mi.summary.refund_or_owed` | Michigan Refund (+) or Amount Owed (-) | `mi.mi1040.l34 - mi.mi1040.l25` | whole dollars | MI-1040 Lines 36, 37, 39 |
| `mi.scope` | Michigan Tier 1 scope boundary check | Emits `Unsupported` for non-resident/part-year (`Schedule NR`), `mi.local_tax_applicable` (City Income Tax), `mi.other_state_credit_claimed`, Homestead/Farmland/Home Heating credits, Schedule 1 unsupported lines, or `mi.unsupported.*` | boolean | MI-1040 & MI-1040-Book (2025) |

## Conditions and edge cases

- **Head of Household / Qualifying Surviving Spouse mapping:** Unlike federal Form 1040, Michigan Form MI-1040 Line 7 has only three filing statuses (`Single`, `Married filing jointly`, `Married filing separately`). Federal `hoh` and `qss` filers must check `Single` on MI-1040 Line 7 (`MI-1040-Book (2025) p.10, Line 7`).
- **Dependents & Federal Credit Phaseout Independence:** Michigan allows a `$5,800` personal exemption for every qualifying child or qualifying relative under the IRC, even when AGI exceeds the federal phaseout for CTC/ODC (`MI-1040-Book (2025) p.10, Line 9a`).
- **Dependent filer (`Line 9e`):** If the taxpayer can be claimed as a dependent on another person's return, Line 9a is `$0` and Line 9e is `$1,500` (`MI-1040-Book (2025) p.10, Line 9e`).
- **Retirement/Pension Subtraction vs. Michigan Standard Deduction (Form 4884 / Worksheet 2):**
  - Taxpayers born before 1946 use Form 4884 Section A (unlimited qualifying federal/MI public retirement + private retirement up to `$65,897` single/MFS or `$131,794` MFJ, reduced by military/RR on Sch 1 Line 11) and may also claim the Schedule 1 Line 28 investment income deduction (`$14,688` single/MFS, `$29,376` MFJ, reduced by retirement subtractions).
  - Taxpayers where the older spouse (on MFJ) was born between `1946-01-01` and `1966-12-31` qualify for **Form 4884 Section D (Worksheet 3.3)** at the TY2025 **75%** phase-in (`$49,423` single/MFS; `$98,846` MFJ). If born `1946-01-01` through `1959-01-01` and age 67+, they compare Worksheet 2 (Tier 2 or Tier 3 Michigan Standard Deduction) against Form 4884 and claim the larger subtraction (`Form 4884-Instr (2025) pp.22–23`).
  - Taxpayers born after `1966-12-31` receive `$0` retirement subtraction on Form 4884 unless qualifying for SSA-exempt pre-2013 retiree / fire-police-corrections exceptions (`Form 4884-Instr (2025) p.20`).
  - Note: For MFS filers, single limits apply on Form 4884 (`Form 4884-Instr (2025) p.21`).
- **Rounding:** Report all amounts in whole dollars: round down `< $0.50`, round up `>= $0.50` (`Money::round_dollars`, `MI-1040-Book (2025) p.5`).
- **Explicit Tier 1 `Unsupported` boundaries & Check 8 export-refusal readiness:**
  - `mi.scope` declares and reads `mi.residency`, `mi.local_tax_applicable`, `mi.other_state_credit_claimed`, and `mi.unsupported.*` (including `"mi.unsupported.test"` used by `t4a-testkit` Check 8) so `export_pdf` refuses whenever an `Unsupported` diagnostic is active.
  - `mi.residency != full_year_resident` -> emits `Diagnostic::unsupported` with ID `"mi.residency"` (Schedule NR required).
  - `mi.local_tax_applicable = true` -> emits `Diagnostic::unsupported` with ID `"mi.local_tax_applicable"` (City Income Tax, e.g., City of Detroit Form 5118/5119/5120, is a separate municipal return; `MI-1040-Book (2025) p.2, p.5`).
  - `mi.other_state_credit_claimed = true` -> emits `Diagnostic::unsupported` with ID `"mi.other_state_credit_claimed"` (MI-1040 Line 18 requires other-state return allocation).
  - Non-zero federal Schedule SE deduction (`us.sch1.l15` > `0`) -> `Unsupported` (Michigan Schedule 1 Line 2 requires adding back federal SE tax deduction, `Sch 1 Instr p.13`).
  - `mi.unsupported.*` marker keys (Homestead Property Tax Credit `MI-1040CR`, Home Heating Credit `MI-1040CR-7`, Farmland `MI-1040CR-5`, Use Tax `Worksheet 1`, etc.) -> `Unsupported`.
- **Zero-income baseline readiness (`t4a-testkit` Check 3):**
  - Setting only `us.filing_status` (`single` or `mfj`), `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out = true`, and `mi.residency = "full_year_resident"` with `$0` income produces `mi.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
  - All optional state facts (`mi.estimated_payments`, `mi.other_state_credit_claimed`, `mi.local_tax_applicable`, `mi.special_exemption_count`, `mi.disabled_veteran_count`, `mi.stillbirth_cert_count`, `mi.retirement.public_benefits`, `mi.retirement.ssa_exempt_*`, `mi.retirement.retired_by_2013_*`, `mi.retirement.police_fire_corrections`) default cleanly (`$0` / `0` / `false`) when unset. Note that Homestead Property Tax Credit and Home Heating Credit (`MI-1040CR` / `MI-1040CR-7`) are not silently inferred at `$0` income; they are out-of-scope unless claimed via `mi.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/mi/mi-single-w2.toml`) | Single, age 32, W-2 wages `$75,000`, MI withholding `$3,000` | `us.f1040.l11a = $75,000`, `mi.mi1040.l15 = $5,800`, `mi.mi1040.l16 = $69,200`, `mi.mi1040.l17 = $2,941`, `mi.summary.refund_or_owed = $59` |
| Hand-derived (`fixtures/states/2025/mi/mi-mfj-dependents.toml`) | MFJ, 2 dependents (`us.person.0`, `us.person.1`), W-2 wages `$80,000 + $40,000 = $120,000`, MI withholding `$4,200` | `us.f1040.l11a = $120,000`, `mi.mi1040.l9a = $23,200`, `mi.mi1040.l16 = $96,800`, `mi.mi1040.l17 = $4,114`, `mi.summary.refund_or_owed = $86` |
| Hand-derived (`fixtures/states/2025/mi/mi-senior-ss-retirement.toml`) | Single, born `1961-06-15` (age 64), 1099-R private pension `$60,000`, 1099-INT `$5,000`, SSA-1099 `$24,000` | `us.f1040.l6b = $20,400`, `us.f1040.l11a = $85,400`, `mi.sch1.l14 = $20,400`, `mi.f4884.l19 = $49,423`, `mi.mi1040.l14 = $15,577`, `mi.mi1040.l16 = $9,777`, `mi.mi1040.l17 = $416` (`9777 * 4.25% = 415.5225 -> $416`) |
| Hand-derived (`fixtures/states/2025/mi/mi-investor-cg-treasury.toml`) | Single, age 40, W-2 `$60,000` (MI withholding `$2,500`), 1099-INT `$2,000` ordinary + `$8,000` U.S. Treasury (`box3`), LTCG `$25,000` | `us.f1040.l11a = $95,000`, `mi.sch1.l10 = $8,000`, `mi.mi1040.l14 = $87,000`, `mi.mi1040.l16 = $81,200`, `mi.mi1040.l17 = $3,451`, `mi.summary.refund_or_owed = -$951` |
| Hand-derived (`fixtures/states/2025/mi/mi-high-earner-city-unsupported.toml`) | Single, W-2 `$400,000` (MI withholding `$16,000`), `mi.local_tax_applicable = true` (City of Detroit resident) | `us.f1040.l11a = $400,000`, `mi.summary.agi = $400,000`, `mi.mi1040.l16 = $394,200`, `mi.mi1040.l17 = $16,754`, `expected_unsupported = ["mi.local_tax_applicable"]` |

## Changes from prior year

- **TY2024 -> TY2025 (`MI-1040-Book (2025) p.2`, `MCL 206.30`):**
  - Personal exemption indexed to **`$5,800`** for TY2025 (and Special exemption to **`$3,400`**; Stillbirth exemption **`$5,800`**).
  - Lowering MI Costs Act (PA 4 of 2023) retirement subtraction phase-in advanced from `50%` (TY2024) to **`75%`** (TY2025), raising the Section D / Worksheet 3.3 cap to **`$49,423` (Single/MFS) / `$98,846` (MFJ)** and extending eligibility to taxpayers born prior to January 1, 1967 (`Form 4884-Instr (2025) pp.20, 25`).
  - Section A private pension cap and Schedule 1 Line 28 senior investment cap indexed to `$65,897 / $131,794` and `$14,688 / $29,376`, respectively.
  - Added Line 20 Credit for Organ Donation Expenses (up to `$10,000` one-time nonrefundable) and PA 24 of 2025 IRC decoupling adjustments on Schedule 1 Lines 8/23.

## Open questions

- Confirm whether `mi.local_tax_applicable` should remain the sole Tier 1 boundary ID for City of Detroit / Michigan city income taxes or whether city-specific forms (`Form 5118`/`5119`) will be modeled in a later wave (`register_tier1_resident_interview` uses `mi.local_tax_applicable`).

## Verification Log

- **Source & Hash Verification (`2026-11-21`):** Ran `cargo xtask fetch-sources --filter mi-2025.toml` against `$env:T4A_CACHE_DIR`; all 9 sources (`mi-treasury.mi1040.2025`, `mi-treasury.mi1040-book.2025`, `mi-treasury.schedule1.2025`, `mi-treasury.schedule1-instr.2025`, `mi-treasury.schedulew.2025`, `mi-treasury.f4884.2025`, `mi-treasury.f4884-instr.2025`, `mi-leg.mcl206-51.2025`, `mi-leg.mcl206-30.2025`) passed SHA-256 verification.
- **Primary PDF & Statute Audit (`pymupdf` & HTML):** Independently verified from cached primary sources:
  - `MCL 206.51` & `MI-1040` / `MI-1040-Book` (pp.2, 10, Line 17): `4.25%` flat tax rate; April 15, 2026 filing due date (`MI-1040` p.1; `MI-1040-Book` p.4); whole-dollar half-away rounding (`MI-1040-Book` p.5); HOH/QSS mapped to `Single` (`MI-1040-Book` p.10, Line 7).
  - `MCL 206.30` & `MI-1040` Lines 9a–9e: `$5,800` personal exemption, `$3,400` special disability, `$500` disabled veteran, `$5,800` stillbirth, `$1,500` dependent-filer exemption (`MI-1040` p.1; `MI-1040-Book` p.10).
  - `Form 4884`, `Form 4884 Instructions` (pp.18–25), `Schedule 1`, & `Schedule 1 Instructions` (pp.14, 17): U.S. government obligation interest (Sch 1 Line 10), taxable Social Security / military active-duty pay (Sch 1 Line 14), Lowering MI Costs Act TY2025 `75%` phase-in (`$49,423` Single/MFS, `$98,846` MFJ for birth years `1946`–`1966`, Worksheet 3.3 / Form 4884 Line 19), Section A (`$65,897` / `$131,794`), Section B (`$20,000` / `$40,000` + `$15,000` / `$30,000`), Section C (`$15,000` / `$30,000`), Tier 2/3 Michigan Standard Deduction (Worksheet 2), and Senior Investment deduction (`$14,688` / `$29,376`, Sch 1 Line 28).
  - Credits & local boundaries (`MI-1040` p.2; `MI-1040-Book` pp.2, 5, 11): `30%` Michigan EITC (Line 28b), City of Detroit / City Income Tax separate return (`MI-1040-Book` pp.2, 5), Homestead Property Tax Credit (`MI-1040CR` / `CR-2`), Farmland (`MI-1040CR-5`), and Home Heating Credit (`MI-1040CR-7`).
- **Z3 & Param Verification:** Verified `crates/t4a-states-2025/params/mi.toml` parses via `tomllib` and passes `python formal/z3/verify_brackets.py` (`[flat_tax]` proofs for all 5 filing statuses).
- **Scenario, Federal Check & Conformance Readiness:** Verified all 5 fixtures under `fixtures/states/2025/mi/*.toml` parse cleanly, contain zero derived federal nodes in `[facts]`, match federal lines with zero unread facts via `cargo run -p t4a-cli -- check <tmp>` (federal-only), and satisfy hand-derived `Money::round_dollars` arithmetic. Clarified derived federal nodes, `mi.sch1.l28` Schedule 1 Line 23 phrasing, and explicit Check 3 / Check 8 guarantees in this spec.
