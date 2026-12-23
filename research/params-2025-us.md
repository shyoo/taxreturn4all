# TY2025 federal parameters — index

What is in [`crates/t4a-fed-2025/params.toml`](../crates/t4a-fed-2025/params.toml), and where each
value comes from. The TOML is authoritative; this page is for reading. Sources are registered in
[`research/sources/us-2025-params.toml`](sources/us-2025-params.toml); `cargo xtask fetch-sources`
downloads and hash-checks them. Short names: **i1040** = 2025 Form 1040 instructions,
**RP 24-40** = Rev. Proc. 2024-40, **OBBBA** = P.L. 119-21. Filing statuses: S, MFJ, MFS, HOH, QSS.

Retrieved 2026-10-21. Every value below was read in the 2025 edition of the cited document (edition
checked on the document). Where P.L. 119-21 changed an RP 24-40 figure for 2025, the law's value is
used as printed in the 2025 forms.

| Group (`params.toml`) | Values | Citation |
|---|---|---|
| `tax_brackets` | 10/12/22/24/32/35/37%. Bracket floors — S: 11,925 / 48,475 / 103,350 / 197,300 / 250,525 / 626,350. MFJ & QSS: 23,850 / 96,950 / 206,700 / 394,600 / 501,050 / 751,600. MFS: as S but 37% over 375,800. HOH: 17,000 / 64,850 / 103,350 / 197,300 / 250,500 / 626,350 | RP 24-40 §2.01; i1040 p.80 Tax Computation Worksheet (matches, tested); OBBBA §70101 changes start 2026 |
| `tax_table` | Tax Table below $100,000; initial boundaries 0/5/15/25, then $25 rows below $3,000 and $50 rows thereafter | i1040 pp.38,68-79; all 2,062 published rows checked |
| `core` | Educator cap 300; qualifying-relative gross income 5,200; child/student/CTC age limits 19/24/17; IRA catch-up age 50, rounding step 10, minimum phased deduction 200; employee SS/Medicare 6.2%/1.45%; direct early-distribution tax 10%; ACTC alternate formula at three children | i1040 pp.93-94,97-98,112,117; Pub 501 pp.12,19; Schedule 8812 lines 4,20; IRC 3101(a),(b)(1) |
| `capital_gains` | 0% up to S 48,350 / MFJ & QSS 96,700 / MFS 48,350 / HOH 64,750; 15% up to S 533,400 / MFJ & QSS 600,050 / MFS 300,000 / HOH 566,700; 20% above | RP 24-40 §2.03; i1040 p.38 QDCGT ws lines 6, 13 |
| `capital_loss` | 3,000 (MFS 1,500) | i1040sd p.3; IRC §1211(b) |
| `kiddie_tax` | Form 8615 if unearned income > 2,700; Form 8814 election if child's gross income > 1,350 and < 13,500 | i8615 p.1; RP 24-40 §2.02 |
| `standard_deduction` | S & MFS 15,750; MFJ & QSS 31,500; HOH 23,625. Additional 1,600 (2,000 if unmarried) per 65+/blind box; 65+ = born before 1961-01-02. Dependent: greater of 1,350 or earned income + 450, up to the basic amount | f1040 p.1; i1040 p.35; OBBBA §70102 (supersedes RP 24-40 §2.15(1): 15,000 / 30,000 / 22,500); RP 24-40 §2.15(2)–(3) |
| `salt` | Cap 40,000 (MFS 20,000), reduced by 30% of MAGI over 500,000 (MFS 250,000), not below 10,000 (MFS 5,000); worksheet computes with 40,000/10,000 and halves for MFS | i1040sca p.1, p.7 (worksheet); OBBBA §70120 |
| `medical` | 7.5% of AGI floor | i1040sca p.1 |
| `student_loan_interest` | Max 2,500; phase-out from MAGI 85,000 over 15,000 (MFJ 170,000 over 30,000); not allowed MFS | i1040 p.98–99; RP 24-40 §2.30 |
| `qbi` | 20%; threshold S/MFS/HOH/QSS 197,300, MFJ 394,600; phase-in to 247,300 / 494,600 | i8995 p.2; i8995a p.1; RP 24-40 §2.27; OBBBA §70105 changes start 2026 |
| `tips_deduction` | Max 25,000 per return; reduced $100 per full $1,000 of MAGI over 150,000 (MFJ 300,000); MFS not allowed | f1040s1a Part II; i1040 p.101; OBBBA §70201 |
| `overtime_deduction` | Max 12,500 (MFJ 25,000); reduced $100 per full $1,000 of MAGI over 150,000 (MFJ 300,000); MFS not allowed | f1040s1a Part III; i1040 p.106; OBBBA §70202 |
| `car_loan_interest_deduction` | Max 10,000; reduced $200 per $1,000 **or part** of MAGI over 100,000 (MFJ 200,000); all statuses | f1040s1a Part IV; i1040 p.109; OBBBA §70203 |
| `senior_deduction` | 6,000 per person born before 1961-01-02, reduced 6% of MAGI over 75,000 (MFJ 150,000); MFS not allowed | f1040s1a Part V; i1040 p.110; OBBBA §70103 |
| `child_tax_credit` | 2,200 per child; 500 other dependent; 5% of MAGI over 200,000 (MFJ 400,000), rounded up to the $1,000; ACTC up to 1,700 per child, 15% of earned income over 2,500 | f1040s8; i1040s8 p.1–2; OBBBA §70104; RP 24-40 §2.05 |
| `eitc` | 0/1/2/3+ children — earned income amount 8,490 / 12,730 / 17,880 / 17,880; max credit 649 / 4,328 / 7,152 / 8,046; credit rate 7.65 / 34 / 40 / 45%; phase-out rate 7.65 / 15.98 / 21.06 / 21.06%; phase-out start 10,620 / 23,350 ×3 (MFJ 17,730 / 30,470 ×3); end 19,104 / 50,434 / 57,310 / 61,555 (MFJ 26,214 / 57,554 / 64,430 / 68,675); investment income limit 11,950 | RP 24-40 §2.06; IRC §32(b)(1); Pub 596 Table 1 and EIC Table |
| `dependent_care` | Expenses up to 3,000 (one) / 6,000 (two+); credit 35% at AGI ≤ 15,000 down 1 point per 2,000 to 20% over 43,000; deemed income 250 / 500 per month; benefit exclusion 5,000 (2,500 MFS in the line-21 case) | f2441 lines 3, 8, 21; i2441 p.2; OBBBA §70405 changes start 2026 |
| `amt` | Exemption S/HOH 88,100, MFJ/QSS 137,000, MFS 68,500; reduced 25% over 626,350 (MFJ/QSS 1,252,700); 26% up to 239,100 (MFS 119,550), 28% above; MFS add-back over 900,350; child exemption ≤ earned income + 9,550 | i6251 p.1, p.9; RP 24-40 §2.11–2.12; OBBBA §70107 changes start 2026 |
| `self_employment` | 92.35% of SE income; none under 400; SS 12.4% up to 176,100; Medicare 2.9%; deduction 50% | f1040sse lines 4a, 7, 10, 11, 13; i1040sse p.1 |
| `additional_medicare` | 0.9% over MFJ 250,000 / MFS 125,000 / S, HOH, QSS 200,000 | i8959 p.1 |
| `niit` | 3.8% over MFJ & QSS 250,000 / MFS 125,000 / S, HOH 200,000 | i8960 p.2, p.23 |
| `estimated_tax` | Safe harbor: smaller of 90% (farm/fish 66⅔%) of 2025 tax or 100% of 2024 tax (110% if 2024 AGI > 150,000; MFS 75,000); no penalty if balance due < 1,000 | i2210 p.1 |
| `hsa` | Self-only 4,300; family 8,550; catch-up (55+) 1,000 | RP 24-25 §2.01(1); i8889 p.4 |
| `ira` | Limit 7,000, catch-up (50+) 1,000. Deduction phase-out if covered: S/HOH 79,000–89,000, MFJ/QSS 126,000–146,000, MFS 0–10,000; if only spouse covered: MFJ 236,000–246,000. Roth: S/HOH 150,000–165,000, MFJ/QSS 236,000–246,000, MFS 0–10,000 | Notice 2024-80 p.4–5; i1040 p.97 |
| `mileage` | Business 70¢, medical/moving 21¢, charitable 14¢ per mile | Notice 2025-5 §3 |

## Not covered here

Items with their own crates or later specs: the 2025 Tax Table rows themselves (how the table
is derived from the brackets belongs to the 1040 line 16 spec),
unrecaptured §1250 / collectibles rates, Form 8962 tables, education credits, saver's credit,
adoption credit, foreign earned income exclusion.

## Open questions

1. **US Code edition.** The only Title 26 text retrievable on 2026-10-21 was the current release point
   (through P.L. 119-121, Oct 2026); the uscode.house.gov per-section viewer was down for
   maintenance. It is cited only for IRC §32(b)(1) EITC percentages and §1211(b), which P.L. 119-21
   did not amend — but later 2026 laws were not checked against those sections. The EITC rates are
   corroborated by RP 24-40's amounts (tested: rate × earned income amount = max credit).
2. **Rev. Proc. section numbering.** docs/CONVENTIONS.md's example cites "Rev. Proc. 2024-40 §3.01",
   but the document puts the adjusted items in SECTION 2 (§2.01–§2.63; §3 is the effective date).
   Citations here use §2.xx as printed; the CONVENTIONS example should probably be corrected.
3. **Dependent care MFS exclusion.** f2441 line 21 limits MFS to 2,500 only "if … you were required to
   enter your spouse's earned income on line 19"; otherwise 5,000. The TOML stores 2,500 for MFS
   with that note; the Form 2441 spec must apply the condition.
4. **Source-id collisions.** Other wave-1 workstreams may register the same documents (e.g.
   `irs.i1040gi.2025`). `fetch-sources` rejects duplicate ids across files, so the coordinator will
   need to keep one registration per document when merging.
5. **Senior / tips / overtime MAGI.** All three use Schedule 1-A line 3 MAGI (AGI plus excluded
   Puerto Rico, Form 2555 and Form 4563 amounts). Not a parameter, recorded for the spec.
