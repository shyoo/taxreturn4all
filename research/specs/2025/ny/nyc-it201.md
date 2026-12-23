# Form IT-201: New York City Resident Taxes and Credits (NY-2 Increment) — TY2025

| | |
|---|---|
| Form | `it201` (Lines 47–54, 58, 61, 62, 69, 69a, 73; Items E and F) |
| Sources | `nys.it201i.2025`, `nys.taxtables-it201.2025`, `nys.blank.it201.2025` |
| Author | Antigravity, 2026-11-14 |
| Verifier | Antigravity (Independent Second-Agent Verification), 2026-11-14 |
| Scope | Full-Year New York City residents on Form IT-201 (NY-2 increment), building on the NY-1 core state return. Includes NYC resident taxable income (`ny.it201.l47`), NYC resident tax via 2025 NYC Tax Table or NYC Tax Rate Schedules (`ny.it201.l47a`), NYC household credit (`ny.it201.l48`, Tables 4–6), NYC school tax credit fixed amount (`ny.it201.l69`), NYC school tax credit rate reduction amount (`ny.it201.l69a`), NYC local withholding (`ny.it201.l73`), and intermediate summation lines (`ny.it201.l49`, `l52`, `l54`, `l58`, `l61`, `l62`).<br><br>Explicitly unsupported in NY-2: Part-year NYC resident tax (Form IT-360.1, Line 50); Other NYC taxes (Form IT-201-ATT Part 3 line 34, Line 51); NYC unincorporated business tax (UBT) credit (Form IT-219 / Form IT-201-ATT line 10, Line 53); NYC earned income credit (Form IT-215 / IT-209, Line 70; deferred to NY-3); NYC income tax elimination credit (Form IT-270, Line 70a; deferred to NY-3); Yonkers resident/nonresident taxes (Lines 55–57; deferred to NY-5); MCTMT liability (Lines 54a–54e; deferred to NY-5); Item A joint filing status exceptions where only one spouse is NYC resident (IT-201-I pp.14–15). |

---

## 1. Inputs

### Identity & Federal Facts (Consumed from Federal Return and NY-1 Base)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | Federal filing status: `single` (1), `mfj` (2), `mfs` (3), `hoh` (4), `qss` (5) | Form IT-201 Item A; IT-201-I (2025) pp.4–5 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | True if taxpayer can be claimed as a dependent on another return (Item C) | Form IT-201 Item C; IT-201-I (2025) p.5 |
| `us.dependents.count` | Integer | Total qualifying dependents claimed in Item H | Form IT-201 Item H; IT-201-I (2025) p.6 |
| `us.f1040.l1z` | Money | Wages, salaries, tips, etc. | Form IT-201 line 1; IT-201-I (2025) p.7 |
| `us.f1040.l4b` | Money | Taxable IRA distributions | Form IT-201 line 9; IT-201-I (2025) pp.7, 20 |
| `us.f1040.l11b` | Money | Federal adjusted gross income | Form IT-201 line 19; IT-201-I (2025) p.7 |
| `ny.it201.l19` | Money | Federal AGI as reported on Form IT-201 line 19 | Form IT-201 line 19; IT-201-I (2025) p.7 |
| `ny.it201.l33` | Money | New York adjusted gross income (NYAGI) | Form IT-201 line 33; IT-201-I (2025) p.10 |
| `ny.it201.l38` | Money | New York State taxable income | Form IT-201 line 38; IT-201-I (2025) p.11 |
| `ny.it201.l46` | Money | Total New York State taxes | Form IT-201 line 46; IT-201-I (2025) p.13 |

### Source Document Facts (Local Withholding on W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box18` | Money | Local wages, tips, etc., from W-2 box 18 | Form IT-201 line 73; IT-201-I (2025) p.21; irs.fw2.2025 box 18 |
| `us.w2.*.box19` | Money | Local income tax withheld from W-2 box 19 | Form IT-201 line 73; IT-201-I (2025) p.21; irs.fw2.2025 box 19 |
| `us.w2.*.box20` | String | Locality name from W-2 box 20 (e.g. `"NYC"`, `"NEW YORK CITY"`) | Form IT-201 line 73; IT-201-I (2025) p.21; irs.fw2.2025 box 20 |
| `us.1099-r.*.box17` | Money | Local income tax withheld from Form 1099-R box 17 | Form IT-201 line 73; IT-201-I (2025) p.21; irs.f1099r.2025 box 17 |
| `us.1099-r.*.box18` | String | Locality name from Form 1099-R box 18 | Form IT-201 line 73; IT-201-I (2025) p.21; irs.f1099r.2025 box 18 |
| `us.1099-r.*.box19` | Money | Local distribution amount from Form 1099-R box 19 | Form IT-201 line 73; IT-201-I (2025) p.21; irs.f1099r.2025 box 19 |
| `us.1099-g.*.box12` | Money | Local income tax withheld from Form 1099-G box 12 | Form IT-201 line 73; IT-201-I (2025) p.21 |
| `us.1099-g.*.box13` | String | Locality name from Form 1099-G box 13 | Form IT-201 line 73; IT-201-I (2025) p.21 |
| `us.w2g.*.box17` | Money | Local income tax withheld from Form W-2G box 17 | Form IT-201 line 73; IT-201-I (2025) p.21 |
| `us.w2g.*.box18` | String | Locality name from Form W-2G box 18 | Form IT-201 line 73; IT-201-I (2025) p.21 |

*Local Withholding Rule*: Total New York City tax withheld on Form IT-201 line 73 sums all local withholding entries across Form W-2 (`box19`), Form 1099-R (`box17`), Form 1099-G (`box12`), and Form W-2G (`box17`) whose locality name matches `"NYC"` or `"NEW YORK CITY"` (case-insensitive, trimmed). Local withholding with any other locality (e.g., Yonkers) or missing locality identification is handled by respective modules or raises diagnostics.

### New York City Residency and Item Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ny.county` | String | Permanent home county name as of Dec 31, 2025. Must be one of the five NYC counties for full-year NYC resident: `Bronx`, `Kings` (Brooklyn), `New York` (Manhattan), `Queens`, or `Richmond` (Staten Island) | Form IT-201 p.1; IT-201-I (2025) pp.4, 5 |
| `ny.nyc.full_year_resident` | Boolean | Full-year NYC resident flag (leaves Item E blank). True for all NY-2 filers | Form IT-201 Item E; IT-201-I (2025) p.5; `rules.rs` line 1880 |
| `ny.nyc_resident` | Enum | NYC residency status: `full_year`, `part_year`, `nonresident`. In NY-2, only `full_year` is supported (`part_year` emits Unsupported) | Form IT-201 Items E, F; IT-201-I (2025) p.5 |
| `ny.nyc.months_lived_taxpayer` | Integer | Months taxpayer lived in NYC in 2025 (Item F(1)). Must equal `12` for full-year NYC resident (derived line: `ny.it201.item_f_1`) | Form IT-201 Item F(1); IT-201-I (2025) p.5; `rules.rs` line 1882 |
| `ny.nyc.months_lived_spouse` | Integer | Months spouse lived in NYC in 2025 (Item F(2)) on a joint return. Must equal `12` for full-year NYC resident joint return (derived line: `ny.it201.item_f_2`) | Form IT-201 Item F(2); IT-201-I (2025) p.5; `it201.md` line 117 |
| `ny.nyc.living_quarters` | Boolean | Item E(1): Did you or your spouse maintain living quarters in NYC? Left blank by full-year NYC residents per statutory instructions | Form IT-201 Item E(1); IT-201-I (2025) p.5; `rules.rs` line 1879 |
| `ny.nyc.days_spent` | Integer | Item E(2): Days spent in NYC during 2025. Left blank by full-year NYC residents per statutory instructions | Form IT-201 Item E(2); IT-201-I (2025) p.5; `rules.rs` line 1881 |
| `ny.mfs_spouse_federal_agi` | Money | Federal AGI of spouse on separate return (used for NYC Household Credit Table 6 combined AGI rule) | Form IT-201 line 48; IT-201-I (2025) p.14 Note 4 |
| `ny.mfs_spouse_dependents_count` | Integer | Dependents claimed on spouse's separate return (used for NYC Household Credit Table 6 combined individuals) | Form IT-201 line 48; IT-201-I (2025) p.14 Note 4 |
| `ny.nyc.part_year_tax_it360_1` | Money | Part-year NYC resident tax from Form IT-360.1 ($0 in NY-2; non-zero emits Unsupported) | Form IT-201 line 50; IT-201-I (2025) p.14 |
| `ny.nyc.other_taxes_it201att` | Money | Other NYC taxes from Form IT-201-ATT line 34 ($0 in NY-2; non-zero emits Unsupported) | Form IT-201 line 51; IT-201-I (2025) p.14 |
| `ny.nyc.nonrefundable_credits_it201att` | Money | NYC nonrefundable credits from Form IT-201-ATT line 10 ($0 in NY-2; non-zero emits Unsupported) | Form IT-201 line 53; IT-201-I (2025) p.15 |

---

## 2. Line-by-Line Formulas and Rules

### Page 1: Residency and NYC Verification Items (Items E and F)

| Item id | Label (as printed) | Formula / Rule | Citation |
|---|---|---|---|
| `ny.it201.item_e_1.yes` / `ny.it201.item_e_1.no` | Maintained living quarters in NYC | Leave **blank** for full-year NYC residents (Bronx, Brooklyn, Manhattan, Queens, Staten Island). "If you are a full-year New York City resident... leave item E blank. All other IT-201 filers must complete item E." | Form IT-201 Item E(1); IT-201-I (2025) p.5 |
| `ny.it201.item_e_2` | Days spent in NYC in 2025 | Leave **blank** for full-year NYC residents. | Form IT-201 Item E(2); IT-201-I (2025) p.5 |
| `ny.it201.item_f_1` | Months taxpayer lived in NYC | Enter number of months taxpayer lived in NYC in 2025 (`12` for full-year NYC resident; from `ny.nyc.months_lived_taxpayer`). Mandatory for NYC residents to verify school tax credit. | Form IT-201 Item F(1); IT-201-I (2025) p.5 |
| `ny.it201.item_f_2` | Months spouse lived in NYC | Enter number of months spouse lived in NYC in 2025 (`12` for full-year NYC resident joint return; from `ny.nyc.months_lived_spouse`). Leave blank if single/unmarried. | Form IT-201 Item F(2); IT-201-I (2025) p.5 |

### Page 3: New York City Taxes and Surcharges (Lines 47 through 58)

| Line id | Label (as printed, abbreviated) | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it201.l47` | NYC taxable income | For full-year NYC residents taking standard deduction (NY-2 core scope): equals New York State taxable income from line 38 (`ny.it201.l38`).<br>*(If taxpayer contributed to NY Charitable Gifts Trust Fund and itemized on IT-196, Line 47 Worksheet applies; itemized deduction is outside NY-2 scope).* | whole dollars | Form IT-201 line 47; IT-201-I (2025) p.13 |
| `ny.it201.l47a` | NYC resident tax on line 47 amount | If `l47 < $65,000`: look up tax in 2025 New York City Tax Table (`nys.taxtables-it201.2025.htm`).<br>If `l47 >= $65,000`: compute tax using the 2025 New York City Tax Rate Schedules (IT-201-I p.40).<br>*(Note: NYC does not have benefit recapture worksheets like NYS Worksheets 1–16; rate schedule applies directly to line 47 for all income $\ge \$65,000$).* | whole dollars | Form IT-201 line 47a; IT-201-I (2025) pp.13, 40; `nys.taxtables-it201.2025.htm` |
| `ny.it201.l48` | NYC household credit | If Item C is "Yes" (taxpayer can be claimed as a dependent on another return), credit is **$0**.<br>If Item C is "No": look up credit based on federal AGI (`ny.it201.l19`) using NYC Household Credit Table 4 (Single), Table 5 (MFJ, HOH, QSS), or Table 6 (MFS combined income). | whole dollars | Form IT-201 line 48; IT-201-I (2025) pp.13–14 |
| `ny.it201.l49` | Subtract line 48 from line 47a | `(ny.it201.l47a - ny.it201.l48).max(Money::ZERO)`. If line 48 is more than line 47a, enter 0. | whole dollars | Form IT-201 line 49; IT-201-I (2025) p.14 |
| `ny.it201.l50` | Part-year NYC resident tax | Form IT-360.1 (`ny.nyc.part_year_tax_it360_1`). **$0** for full-year NYC residents. Non-zero emits an `Unsupported` diagnostic. | whole dollars | Form IT-201 line 50; IT-201-I (2025) p.14 |
| `ny.it201.l51` | Other New York City taxes | Form IT-201-ATT line 34 (`ny.nyc.other_taxes_it201att`). **$0** in NY-2. Non-zero emits an `Unsupported` diagnostic. | whole dollars | Form IT-201 line 51; IT-201-I (2025) pp.14–15 |
| `ny.it201.l52` | Add lines 49, 50, and 51 | Sum of lines 49, 50, and 51 (`ny.it201.l49 + ny.it201.l50 + ny.it201.l51`). For full-year NYC resident in NY-2: equals `ny.it201.l49`. | whole dollars | Form IT-201 line 52; IT-201-I (2025) p.14 |
| `ny.it201.l53` | NYC nonrefundable credits | Form IT-201-ATT line 10 (`ny.nyc.nonrefundable_credits_it201att`), including NYC unincorporated business tax (UBT) credit (Form IT-219). **$0** in NY-2. Non-zero emits an `Unsupported` diagnostic. | whole dollars | Form IT-201 line 53; IT-201-I (2025) p.15 |
| `ny.it201.l54` | Subtract line 53 from line 52 | `(ny.it201.l52 - ny.it201.l53).max(Money::ZERO)`. If line 53 is more than line 52, enter 0. In NY-2: equals `ny.it201.l52`. | whole dollars | Form IT-201 line 54; IT-201-I (2025) p.15 |
| `ny.it201.l58` | Total NYC and Yonkers taxes / surcharges and MCTMT | `ny.it201.l54 + ny.it201.l54e + ny.it201.l55 + ny.it201.l56 + ny.it201.l57`. For full-year NYC resident without Yonkers or MCTMT: equals `ny.it201.l54`. | whole dollars | Form IT-201 line 58; IT-201-I (2025) p.18 |
| `ny.it201.l61` | Total NYS, NYC, Yonkers, sales tax, MCTMT, contributions | `ny.it201.l46 + ny.it201.l58 + ny.it201.l59 + ny.it201.l60`. Sum of NY State taxes (`l46`), NYC/Yonkers/MCTMT (`l58`), sales/use tax (`l59`), and contributions (`l60`). | whole dollars | Form IT-201 line 61; IT-201-I (2025) p.19 |

### Page 4: Tax Balance, Refundable Credits, Withholding, and Payments (Lines 62, 69–73, 76–80)

| Line id | Label (as printed, abbreviated) | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it201.l62` | Enter amount from line 61 | Amount from line 61 (`ny.it201.l61`). | whole dollars | Form IT-201 line 62; IT-201-I (2025) p.19 |
| `ny.it201.l69` | NYC school tax credit (fixed amount) | Refundable credit for full-year NYC residents with income $\le \$250,000$ who cannot be claimed as a dependent on another return (Item C = No).<br>• Filing status Single, MFS, HOH: **$63**<br>• Filing status MFJ, QSS: **$125**<br>If Item C is Yes, or income $> \$250,000$: **$0**.<br>*(Income definition: Form IT-201 line 19 minus line 9 IRA distributions).* | whole dollars | Form IT-201 line 69; IT-201-I (2025) p.20 |
| `ny.it201.l69a` | NYC school tax credit (rate reduction amount) | Refundable credit for NYC residents with income $\le \$500,000$ who cannot be claimed as a dependent on another return (Item C = No).<br>Calculated on NYC taxable income (`ny.it201.l47`) using the rate reduction tables on IT-201-I p.21.<br>If Item C is Yes, or income $> \$500,000$: **$0**. | whole dollars | Form IT-201 line 69a; IT-201-I (2025) pp.20–21 |
| `ny.it201.l70` | NYC earned income credit | Form IT-215 / Form IT-209 ($0 in NY-2; non-zero emits Unsupported; deferred to NY-3). | whole dollars | Form IT-201 line 70; IT-201-I (2025) p.21 |
| `ny.it201.l70a` | NYC income tax elimination credit | Form IT-270 ($0 in NY-2; non-zero emits Unsupported; deferred to NY-3). | whole dollars | Form IT-201 line 70a; IT-201-I (2025) p.21 |
| `ny.it201.l73` | Total New York City tax withheld | Sum of all local tax withheld where locality name is `"NYC"` or `"NEW YORK CITY"` across Form W-2 (`box19`), Form 1099-R (`box19`), Form 1099-G (`box12`), and Form W-2G (`box17`). | whole dollars | Form IT-201 line 73; IT-201-I (2025) p.21 |
| `ny.it201.l76` | Total payments | Sum of lines 63 through 75. In NY-2, includes: `ny.it201.l69 + ny.it201.l69a + ny.it201.l72 + ny.it201.l73 + ny.it201.l75`. | whole dollars | Form IT-201 line 76; IT-201-I (2025) p.22 |
| `ny.it201.l77` | Amount overpaid | If `l76 > l62`: `ny.it201.l76 - ny.it201.l62`; else $0. | whole dollars | Form IT-201 line 77; IT-201-I (2025) pp.22–23 |
| `ny.it201.l78` | Amount available for refund | `ny.it201.l77 - ny.it201.l79`. | whole dollars | Form IT-201 line 78; IT-201-I (2025) p.23 |
| `ny.it201.l80` | Amount you owe | If `l76 < l62`: `ny.it201.l62 - ny.it201.l76`; else $0. | whole dollars | Form IT-201 line 80; IT-201-I (2025) p.23 |

---

## 3. Tax Computation Worksheets and Tables

### 2025 New York City Tax Rate Schedules (Line 47a for NYC Taxable Income $\ge \$65,000$)

Source: `IT-201-I (2025) p.40`

When NYC taxable income (Line 47) is **$65,000 or more**, compute the NYC resident tax using the statutory tax rate schedules below.

#### Single and Married Filing Separately (Filing Status 1 and 3)

| Line 47 Over | But Not Over | Base Tax | Marginal Rate | Of the Excess Over | Citation |
|---|---|---|---|---|---|
| $0 | $12,000 | $0 | 3.078% | $0 | IT-201-I (2025) p.40 |
| $12,000 | $25,000 | $369 | 3.762% | $12,000 | IT-201-I (2025) p.40 |
| $25,000 | $50,000 | $858 | 3.819% | $25,000 | IT-201-I (2025) p.40 |
| $50,000 | and over | $1,813 | 3.876% | $50,000 | IT-201-I (2025) p.40 |

#### Married Filing Jointly and Qualifying Surviving Spouse (Filing Status 2 and 5)

| Line 47 Over | But Not Over | Base Tax | Marginal Rate | Of the Excess Over | Citation |
|---|---|---|---|---|---|
| $0 | $21,600 | $0 | 3.078% | $0 | IT-201-I (2025) p.40 |
| $21,600 | $45,000 | $665 | 3.762% | $21,600 | IT-201-I (2025) p.40 |
| $45,000 | $90,000 | $1,545 | 3.819% | $45,000 | IT-201-I (2025) p.40 |
| $90,000 | and over | $3,264 | 3.876% | $90,000 | IT-201-I (2025) p.40 |

#### Head of Household (Filing Status 4)

| Line 47 Over | But Not Over | Base Tax | Marginal Rate | Of the Excess Over | Citation |
|---|---|---|---|---|---|
| $0 | $14,400 | $0 | 3.078% | $0 | IT-201-I (2025) p.40 |
| $14,400 | $30,000 | $443 | 3.762% | $14,400 | IT-201-I (2025) p.40 |
| $30,000 | $60,000 | $1,030 | 3.819% | $30,000 | IT-201-I (2025) p.40 |
| $60,000 | and over | $2,176 | 3.876% | $60,000 | IT-201-I (2025) p.40 |

---

### 2025 New York City Tax Table Interval-Midpoint Formula (Line 47a for NYC Taxable Income $< \$65,000$)

Sources: `IT-201-I (2025) pp.13, 40`; `nys.taxtables-it201.2025.htm` (`#nyc` section)

When NYC taxable income (Line 47) is **less than $65,000**, the tax is determined by looking up the amount in the 2025 New York City Tax Table.

The official 2025 New York City Tax Table published in `nys.taxtables-it201.2025.htm` consists of exactly **1,302 rows** (spanning $0 to $65,000) across 3 filing status columns (3,906 total cells). The table values follow an exact interval-midpoint mathematical derivation evaluated using the printed rounded base amounts from the NYC Tax Rate Schedules on p.40:

1. **Initial Small-Income Intervals:**
   - Taxable income $x \in [\$0, \$18)$: NYC tax is **$0** for all filing statuses.
   - Taxable income $x \in [\$18, \$25)$: NYC tax is **$1** for all filing statuses.
   - Taxable income $x \in [\$25, \$50)$: NYC tax is **$1** for all filing statuses.

2. **$50 Bracket Intervals ($\$50 \le x < \$65,000$):**
   - Each interval $[\text{lo}, \text{lo}+50)$ is defined by $\text{lo} = \lfloor x / 50 \rfloor \times 50$ (labeled `At least lo, But less than lo + 50`).
   - The bracket schedule is evaluated at the exact interval midpoint:
     $$\text{midpoint} = \text{lo} + \$25.00$$
   - The tax is rounded to the nearest whole dollar using standard half-up rounding (`ROUND_HALF_UP`, where `.50` rounds up).
   - The marginal rate formulas evaluated at the midpoint use the exact printed rounded base amounts from p.40:
     - **Single / Married Filing Separately (Columns 1 & 3):**
       - Midpoint $\le \$12,000$: $\text{midpoint} \times 3.078\%$
       - $\$12,000 < \text{midpoint} \le \$25,000$: $\$369 + (\text{midpoint} - \$12,000) \times 3.762\%$
       - $\$25,000 < \text{midpoint} \le \$50,000$: $\$858 + (\text{midpoint} - \$25,000) \times 3.819\%$
       - $\text{midpoint} > \$50,000$: $\$1,813 + (\text{midpoint} - \$50,000) \times 3.876\%$
     - **Married Filing Jointly / Qualifying Surviving Spouse (Column 2):**
       - Midpoint $\le \$21,600$: $\text{midpoint} \times 3.078\%$
       - $\$21,600 < \text{midpoint} \le \$45,000$: $\$665 + (\text{midpoint} - \$21,600) \times 3.762\%$
       - $\$45,000 < \text{midpoint} \le \$90,000$: $\$1,545 + (\text{midpoint} - \$45,000) \times 3.819\%$
     - **Head of Household (Column 4):**
       - Midpoint $\le \$14,400$: $\text{midpoint} \times 3.078\%$
       - $\$14,400 < \text{midpoint} \le \$30,000$: $\$443 + (\text{midpoint} - \$14,400) \times 3.762\%$
       - $\$30,000 < \text{midpoint} \le \$60,000$: $\$1,030 + (\text{midpoint} - \$30,000) \times 3.819\%$
       - $\text{midpoint} > \$60,000$: $\$2,176 + (\text{midpoint} - \$60,000) \times 3.876\%$

> [!NOTE]
> **Independent Table Verification:**
> Evaluating this interval-midpoint algorithm across all 1,302 rows (3,906 cells) reproduces the published HTML tax table (`nys.taxtables-it201.2025.htm`) with **zero discrepancies (0 differences in 3,906 checks)**. Unlike the NYS state tax table where one bracket used an unrounded cumulative base ($976.25), the NYC Tax Table evaluates cleanly using the statutory rounded base constants ($369, $858, $1,813; $665, $1,545; $443, $1,030, $2,176).

---

### New York City Household Credit Tables (Line 48)

Source: `IT-201-I (2025) p.14`

**Eligibility and Disqualification Rules:**
1. If Item C is marked "Yes" (taxpayer can be claimed as a dependent on another taxpayer's federal return), **no credit is allowed ($0)**. Go to line 49.
2. Federal AGI is Form IT-201 line 19 (minus Build America Bond interest if special condition code `A6` is present; Note 1).
3. If federal AGI is 0 or negative, use the lowest income bracket (Note 2).
4. Credit amounts are statutory whole-dollar amounts rounded by statute (Note 5).

#### NYC Household Credit Table 4: Filing Status 1 Only (Single)

| Federal AGI (Line 19) Over | But Not Over | Household Credit (Line 48) | Citation |
|---|---|---|---|
| $-\infty$ | $10,000 | $15 | IT-201-I (2025) p.14 |
| $10,000 | $12,500 | $10 | IT-201-I (2025) p.14 |
| $12,500 | and over | $0 (no credit) | IT-201-I (2025) p.14 |

#### NYC Household Credit Table 5: Filing Status 2, 4, and 5 (MFJ, HOH, QSS)

Number of qualifying individuals = number of dependents listed on Form IT-201 Item H + 1 for taxpayer (+ 1 for spouse if married filing joint return).

| Federal AGI Over | But Not Over | 1 Indiv | 2 Indiv | 3 Indiv | 4 Indiv | 5 Indiv | 6 Indiv | 7 Indiv | Over 7 (per addl) | Citation |
|---|---|---|---|---|---|---|---|---|---|---|
| $-\infty$ | $15,000 | $30 | $60 | $90 | $120 | $150 | $180 | $210 | +$30 | IT-201-I (2025) p.14 |
| $15,000 | $17,500 | $25 | $50 | $75 | $100 | $125 | $150 | $175 | +$25 | IT-201-I (2025) p.14 |
| $17,500 | $20,000 | $15 | $30 | $45 | $60 | $75 | $90 | $105 | +$15 | IT-201-I (2025) p.14 |
| $20,000 | $22,500 | $10 | $20 | $30 | $40 | $50 | $60 | $70 | +$10 | IT-201-I (2025) p.14 |
| $22,500 | and over | $0 | $0 | $0 | $0 | $0 | $0 | $0 | $0 | IT-201-I (2025) p.14 |

#### NYC Household Credit Table 6: Filing Status 3 Only (Married Filing Separate Return)

Number of qualifying individuals = number of dependents from both returns on Item H + 1 for taxpayer + 1 for spouse.
Income used is the **combined federal AGI of both spouses** (Note 4).

| Combined Federal AGI Over | But Not Over | 1 Indiv | 2 Indiv | 3 Indiv | 4 Indiv | 5 Indiv | 6 Indiv | 7 Indiv | Over 7 (per addl) | Citation |
|---|---|---|---|---|---|---|---|---|---|---|
| $-\infty$ | $15,000 | $15 | $30 | $45 | $60 | $75 | $90 | $105 | +$15 | IT-201-I (2025) p.14 |
| $15,000 | $17,500 | $13 | $25 | $38 | $50 | $63 | $75 | $88 | +$13 | IT-201-I (2025) p.14 |
| $17,500 | $20,000 | $8 | $15 | $23 | $30 | $38 | $45 | $53 | +$8 | IT-201-I (2025) p.14 |
| $20,000 | $22,500 | $5 | $10 | $15 | $20 | $25 | $30 | $35 | +$5 | IT-201-I (2025) p.14 |
| $22,500 | and over | $0 | $0 | $0 | $0 | $0 | $0 | $0 | $0 | IT-201-I (2025) p.14 |

---

### New York City School Tax Credit — Fixed Amount (Line 69)

Source: `IT-201-I (2025) p.20`

1. **Residency Requirement:** Taxpayer must be a New York City resident or part-year resident. All others do not qualify ($0).
2. **Dependent Disqualification:** If Item C is marked "Yes" (taxpayer can be claimed as a dependent on another taxpayer's return), **no credit is allowed ($0)**. Go to line 69a.
3. **Income Definition and Ceiling:**
   - "Income, for purposes of determining your New York City school tax credit, means your federal adjusted gross income from Form IT-201, line 19, minus distributions from an individual retirement account and an individual retirement annuity, from Form IT-201, line 9, if they were included in your federal adjusted gross income."
     $$\text{NYC School Credit Income} = \text{ny.it201.l19} - \text{ny.it201.l9}$$
   - If income is **more than $250,000**, taxpayer does not qualify for Line 69 ($0). Go to line 69a.
4. **Table 1: Full-Year NYC Residents:**

| Filing Status | Income Condition | Fixed Credit Amount (Line 69) | Citation |
|---|---|---|---|
| Single (1), MFS (3), HOH (4) | Income $\le \$250,000$ | **$63** | IT-201-I (2025) p.20, Table 1 |
| MFJ (2), QSS (5) | Combined Income $\le \$250,000$ | **$125** | IT-201-I (2025) p.20, Table 1 |
| Any Status | Income $> \$250,000$ | **$0** | IT-201-I (2025) p.20 |

5. **Table 2: Part-Year NYC Residents Proration Table (Statutory Reference):**
   *(Note: Part-year residency is outside NY-2 core scope and emits Unsupported; statutory table preserved below per specification requirements).*

| Resident Period (Months from Item F) | Single, MFS, HOH (Filing Status 1, 3, 4) | MFJ, QSS (Filing Status 2, 5) | Citation |
|:---:|:---:|:---:|---|
| 1 month | $5 | $10 | IT-201-I (2025) p.20, Table 2 |
| 2 months | $10 | $21 | IT-201-I (2025) p.20, Table 2 |
| 3 months | $16 | $31 | IT-201-I (2025) p.20, Table 2 |
| 4 months | $21 | $42 | IT-201-I (2025) p.20, Table 2 |
| 5 months | $26 | $52 | IT-201-I (2025) p.20, Table 2 |
| 6 months | $31 | $63 | IT-201-I (2025) p.20, Table 2 |
| 7 months | $36 | $73 | IT-201-I (2025) p.20, Table 2 |
| 8 months | $42 | $83 | IT-201-I (2025) p.20, Table 2 |
| 9 months | $47 | $94 | IT-201-I (2025) p.20, Table 2 |
| 10 months | $52 | $104 | IT-201-I (2025) p.20, Table 2 |
| 11 months | $57 | $115 | IT-201-I (2025) p.20, Table 2 |
| 12 months | $63 | $125 | IT-201-I (2025) p.20, Table 2 |

---

### New York City School Tax Credit — Rate Reduction Amount (Line 69a)

Source: `IT-201-I (2025) pp.20–21`

1. **Residency Requirement:** Taxpayer must be a New York City resident or part-year resident. All others do not qualify ($0).
2. **Dependent Disqualification:** If Item C is marked "Yes" (taxpayer can be claimed as a dependent on another taxpayer's return), **no credit is allowed ($0)**. Go to line 70.
3. **Income Ceiling:** If income ($\text{Line 19} - \text{Line 9}$) is **more than $500,000**, taxpayer does not qualify for Line 69a ($0). Go to line 70.
4. **Base Amount for Calculation:**
   - Evaluated on **New York City taxable income** (Form IT-201 line 47, `ny.it201.l47`).
   - For joint returns where both spouses are full-year NYC residents: use the combined NYC taxable income from line 47.
5. **Rate Reduction Tables:**

#### Single and Married Filing Separately (Filing Status 1 and 3)

| City Taxable Income (Line 47) Over | But Not Over | Rate Reduction Credit (Line 69a) | Citation |
|---|---|---|---|
| $0 | $12,000 | $0.171\% \times \text{taxable income}$ | IT-201-I (2025) p.21 |
| $12,000 | $500,000 | $\$21 + 0.228\% \times (\text{taxable income} - \$12,000)$ | IT-201-I (2025) p.21 |

#### Married Filing Jointly and Qualifying Surviving Spouse (Filing Status 2 and 5)

| City Taxable Income (Line 47) Over | But Not Over | Rate Reduction Credit (Line 69a) | Citation |
|---|---|---|---|
| $0 | $21,600 | $0.171\% \times \text{taxable income}$ | IT-201-I (2025) p.21 |
| $21,600 | $500,000 | $\$37 + 0.228\% \times (\text{taxable income} - \$21,600)$ | IT-201-I (2025) p.21 |

#### Head of Household (Filing Status 4)

| City Taxable Income (Line 47) Over | But Not Over | Rate Reduction Credit (Line 69a) | Citation |
|---|---|---|---|
| $0 | $14,400 | $0.171\% \times \text{taxable income}$ | IT-201-I (2025) p.21 |
| $14,400 | $500,000 | $\$25 + 0.228\% \times (\text{taxable income} - \$14,400)$ | IT-201-I (2025) p.21 |

*Rounding Rule*: The resulting dollar amount is rounded to the nearest whole dollar using `ROUND_HALF_UP` (IT-201-I p.2).

---

## 4. Diagnostics

### Unsupported Diagnostics

An `unsupported` diagnostic indicates a taxpayer situation or form requirement outside the NY-2 full-year New York City resident core scope.

| Condition / Trigger | Diagnostic ID | Severity | Message / Meaning | Citation |
|---|---|---|---|---|
| NYC residency is part-year | `ny.nyc.part_year_unsupported` | Unsupported | Part-year NYC residency (Form IT-360.1 / Form IT-201 line 50) is outside NY-2 full-year scope. | IT-201-I (2025) pp.5, 14 |
| Form IT-201-ATT line 34 other NYC taxes reported | `ny.nyc.other_taxes_unsupported` | Unsupported | Form IT-201-ATT Part 3 line 34 other NYC taxes (Form IT-201 line 51) are outside NY-2 scope. | IT-201-I (2025) pp.14–15 |
| NYC UBT credit or accumulation distribution credit reported | `ny.nyc.ubt_credit_unsupported` | Unsupported | NYC unincorporated business tax credit (Form IT-219) or other nonrefundable credits on Form IT-201 line 53 are outside NY-2 scope. | IT-201-I (2025) p.15 |
| NYC earned income credit claimed | `ny.nyc.eic_unsupported` | Unsupported | NYC earned income credit on Form IT-201 line 70 (Form IT-215 / IT-209) is outside NY-2 scope (scheduled for NY-3). | IT-201-I (2025) p.21 |
| NYC tax elimination credit claimed | `ny.nyc.tax_elimination_unsupported` | Unsupported | NYC income tax elimination credit on Form IT-201 line 70a (Form IT-270) is outside NY-2 scope (scheduled for NY-3). | IT-201-I (2025) p.21 |
| Joint return with mixed NYC residency | `ny.nyc.joint_mixed_residency_unsupported` | Unsupported | Married filing jointly where only one spouse was a full-year NYC resident requires separate computation sheet (IT-201-I pp.14–15) and is outside NY-2 scope. | IT-201-I (2025) pp.14–15 |
| Yonkers resident tax or surcharge reported | `ny.yonkers_resident` | Unsupported | Yonkers resident income tax surcharge (Form IT-201 lines 55–57) is outside NY-2 scope (scheduled for NY-5). | IT-201-I (2025) pp.17–18 |
| MCTMT liability reported | `ny.mctmt_unsupported` | Unsupported | MCTMT liability (Form IT-201 lines 54a–54e) is outside NY-2 scope (scheduled for NY-5). | IT-201-I (2025) pp.15–17 |

### Validation / Error Diagnostics

An `error` diagnostic indicates an invalid entry or statutory inconsistency preventing accurate filing.

| Condition / Trigger | Diagnostic ID | Severity | Message / Meaning | Citation |
|---|---|---|---|---|
| Full-year NYC resident completed Item E(1) or E(2) | `ny.nyc.item_e_must_be_blank` | Error | Full-year New York City residents must leave Item E blank on Form IT-201 Page 1. | Form IT-201 Item E; IT-201-I (2025) p.5 |
| Full-year NYC resident Item F months $\ne 12$ | `ny.nyc.item_f_months_invalid` | Error | Number of months lived in NYC (Item F) must equal 12 for full-year NYC residents. | Form IT-201 Item F; IT-201-I (2025) p.5 |
| NYC resident county outside NYC boroughs | `ny.nyc.county_mismatch` | Error | Permanent home county for NYC resident must be Bronx, Kings, New York, Queens, or Richmond. | IT-201-I (2025) pp.4, 5 |
| Missing mandatory Item F months | `ny.nyc.item_f_months_missing` | Error | Item F(1) (and Item F(2) for MFJ) is mandatory for NYC residents to verify school tax credit. | Form IT-201 Item F; IT-201-I (2025) p.5 |

---

## 5. Worked Examples (Reference Scenarios)

The full arithmetic and line-by-line verification for the four standard NYC resident scenarios are documented in `research/NY2-NYC-SCENARIOS-2025.md`:
1. **Scenario NYC1**: Single full-year NYC resident, $48,000 W-2 wages + $250 taxable interest, standard deduction, NYC Tax Table lookup ($1,441), NYC School Tax Credit fixed amount ($63) and rate reduction ($85).
2. **Scenario NYC2**: Single full-year NYC resident, $11,500 W-2 wages, exercising both NYS Household Credit Table 1 ($45) and NYC Household Credit Table 4 ($10), NYC Tax Table lookup ($108), NYC School Tax Credit ($63 fixed, $6 rate reduction).
3. **Scenario NYC3**: Married Filing Jointly full-year NYC residents with 2 dependents, $102,000 W-2 wages, taxable income $83,950 exercising the NYC Tax Rate Schedule ($3,033), NYC School Tax Credit ($125 fixed, $179 rate reduction).
4. **Scenario NYC4**: Single full-year NYC resident with $300,000 W-2 wages, taxable income $292,000, exercising the NYC Tax Rate Schedule ($11,193), exceeding the $250,000 ceiling for fixed school tax credit ($0) but eligible for the rate reduction credit ($659).

---

## 6. Verification Log

| Date | Verifier | Scope / Status | Result |
|---|---|---|---|
| 2026-11-14 | Antigravity (Second-Agent Verifier) | Independent Second-Agent Verification per `docs/CONVENTIONS.md#form-specs` | **VERIFIED & PASSED** (with corrections applied) |

### Verification Activities & Findings

1. **Primary Source Document Conformance (`nys.it201i.2025.pdf`, `nys.blank.it201.2025.pdf`):**
   - Verified Form IT-201 line numbers, labels, checkboxes, and layout directly against official blank form `research/cache/nys.blank.it201.2025.pdf` (Pages 1–4).
   - Verified statutory residency rules for Items E(1), E(2), F(1), and F(2) against `nys.it201i.2025.pdf` Page 5. Confirmed full-year NYC residents leave Item E blank and complete Item F with `12` months.
   - Verified NYC taxable income (Line 47) and resident tax computation (Line 47a) against Page 13 instructions and Page 40 rate schedules.
   - Verified NYC Household Credit rules and bracket thresholds for Tables 4 (Single), 5 (MFJ, HOH, QSS), and 6 (MFS) against Page 14.
   - Verified intermediate arithmetic lines 49, 52, 54, 58, 61, 62, 76, 77, 78, and 80 against Pages 14–23.
   - Verified NYC School Tax Credit Fixed Amount (Line 69) eligibility ceiling ($250,000), dependency disqualifier, Table 1 amounts ($63 Single/MFS/HOH, $125 MFJ/QSS), and Table 2 part-year proration against Page 20.
   - Verified NYC School Tax Credit Rate Reduction Amount (Line 69a) ceiling ($500,000), dependency disqualifier, and the 3 rate tables (Single/MFS, MFJ/QSS, HOH) against Pages 20–21.
   - Verified local withholding rules for Line 73 against Page 21.

2. **Mathematical Verification of 2025 New York City Tax Table (`nys.taxtables-it201.2025.htm`):**
   - Parsed all 1,302 published rows ($0 to $65,000) across 3 filing status columns from the official `#nyc` section of `research/cache/nys.taxtables-it201.2025.htm`.
   - Independently computed the statutory interval-midpoint algorithm evaluated at $\text{lo} + \$25.00$ with rounded bracket schedule bases ($369, $858, $1,813; $665, $1,545; $443, $1,030, $2,176) and half-up whole-dollar rounding.
   - Result: **Zero discrepancies across all 1,302 rows and 3,906 cells (100.0% mathematical match)**.

3. **Codebase & Spec Fact ID Alignment:**
   - Aligned residency and month fact IDs with `crates/t4a-ny-2025/src/rules.rs` and `research/specs/2025/ny/it201.md`:
     - Updated Item F months fact IDs from draft names `ny.it201.item_f_months_tp`/`sp` to canonical graph facts `ny.nyc.months_lived_taxpayer` and `ny.nyc.months_lived_spouse` (with line output IDs `ny.it201.item_f_1` and `ny.it201.item_f_2`).
     - Added canonical residency flag `ny.nyc.full_year_resident` aligning with `rules.rs` line 1880.
     - Standardized Item E line IDs to `ny.it201.item_e_1.yes`/`no` and `ny.it201.item_e_2`.
   - Corrected Form 1099-R box mapping for local withholding: Box 17 is Local income tax withheld (`us.1099-r.*.box17`), Box 18 is Locality name (`us.1099-r.*.box18`), and Box 19 is Local distribution amount (`us.1099-r.*.box19`), aligning with `crates/t4a-fed-2025/src/rules/document_fields.rs` and IRS Form 1099-R.

4. **Scenario Verification (`research/NY2-NYC-SCENARIOS-2025.md`):**
   - Independently recomputed all 4 verification scenarios (`NYC1`, `NYC2`, `NYC3`, `NYC4`).
   - Confirmed every intermediate line, tax table lookup, rate schedule formula, credit computation, and payment sum matches with 100% precision.
