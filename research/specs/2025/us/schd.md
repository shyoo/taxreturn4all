# Schedule D and capital-gain worksheets — TY2025

| | |
|---|---|
| Form | `schd` |
| Sources | `irs.blank.f1040sd.2025`, `irs.i1040sd.2025`, `irs.p550.2025`, `irs.f6251.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent verification agent, 2026-10-21 — every declared line and parameter, all 13 carryover / 7 rate28 / 18 unrecaptured1250 / 47 tax worksheet rows and every listed example checked against cached 2025 Schedule D pp.1–2, i1040sd pp.10–16, Pub 550 pp.83,102; Form6251 p.2 transfers checked; specialty implementation remains unsupported Integration recheck 2026-10-22: scope and corrections recorded under Open questions. |
| Scope | Partially supported: ordinary capital assets, broker adjustments, carryovers, distributed collectibles/1250 gains; specialty transactions below unsupported |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-div.*.box2a` / `.box2b` / `.box2d` | Money | Capital gain distributions and subsets | irs.i1040sd.2025 pp.6,11–13 |
| `us.capital_loss.prior.*` | Money, signed | Prior return taxable income before zero-floor, Schedule D lines7/15/16/21; taxpayer allocation | irs.i1040sd.2025 p.10 |
| `us.capital_sales.*` | Lot records | Acquisition/sale dates, proceeds, supported basis, reporting category, collectibles flag | irs.i1040sd.2025 pp.2,10–11 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.schd.l0.qof` | QOF investment disposed? | Taxpayer answer; yes triggers unsupported Form8997/QOF handling and required Form8949 | none | irs.blank.f1040sd.2025 p.1, header; irs.i1040sd.2025 p.10 |
| `us.schd.l1a.d` | eligible direct short-term column d | Σ eligible direct broker proceeds | dollars | irs.blank.f1040sd.2025 p.1, line 1a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1a.e` | eligible direct short-term column e | Σ eligible direct broker basis | dollars | irs.blank.f1040sd.2025 p.1, line 1a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1a.h` | eligible direct short-term column h | Σ eligible direct broker gain = (d) − (e) | dollars | irs.blank.f1040sd.2025 p.1, line 1a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1b.d` | A/G column d | Σ Form 8949 A/G column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 1b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1b.e` | A/G column e | Σ Form 8949 A/G column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 1b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1b.g` | A/G column g | Σ Form 8949 A/G column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 1b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l1b.h` | A/G column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 1b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l2.d` | B/H column d | Σ Form 8949 B/H column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 2; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l2.e` | B/H column e | Σ Form 8949 B/H column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 2; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l2.g` | B/H column g | Σ Form 8949 B/H column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 2; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l2.h` | B/H column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 2; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l3.d` | C/I column d | Σ Form 8949 C/I column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 3; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l3.e` | C/I column e | Σ Form 8949 C/I column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 3; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l3.g` | C/I column g | Σ Form 8949 C/I column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 3; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l3.h` | C/I column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 3; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8a.d` | eligible direct long-term column d | Σ eligible direct broker proceeds | dollars | irs.blank.f1040sd.2025 p.1, line 8a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8a.e` | eligible direct long-term column e | Σ eligible direct broker basis | dollars | irs.blank.f1040sd.2025 p.1, line 8a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8a.h` | eligible direct long-term column h | Σ eligible direct broker gain = (d) − (e) | dollars | irs.blank.f1040sd.2025 p.1, line 8a; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8b.d` | D/J column d | Σ Form 8949 D/J column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 8b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8b.e` | D/J column e | Σ Form 8949 D/J column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 8b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8b.g` | D/J column g | Σ Form 8949 D/J column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 8b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l8b.h` | D/J column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 8b; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l9.d` | E/K column d | Σ Form 8949 E/K column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 9; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l9.e` | E/K column e | Σ Form 8949 E/K column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 9; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l9.g` | E/K column g | Σ Form 8949 E/K column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 9; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l9.h` | E/K column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 9; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l10.d` | F/L column d | Σ Form 8949 F/L column (d) | dollars | irs.blank.f1040sd.2025 p.1, line 10; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l10.e` | F/L column e | Σ Form 8949 F/L column (e) | dollars | irs.blank.f1040sd.2025 p.1, line 10; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l10.g` | F/L column g | Σ Form 8949 F/L column (g) | dollars | irs.blank.f1040sd.2025 p.1, line 10; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l10.h` | F/L column h | Column (d) − (e) + (g) | dollars | irs.blank.f1040sd.2025 p.1, line 10; irs.i1040sd.2025 pp.10–11 |
| `us.schd.l4` | Other short-term gains | Forms 6252/4684/6781/8824; unsupported phase 1 | dollars | irs.blank.f1040sd.2025 p.1, line 4 |
| `us.schd.l5` | Short-term pass-through | Schedule K-1 net short-term; unsupported phase 1 | dollars | irs.blank.f1040sd.2025 p.1, line 5 |
| `us.schd.l6` | Short-term carryover | Negative of `us.schd.ws.carryover.l8` | dollars | irs.blank.f1040sd.2025 p.1, line 6 |
| `us.schd.l7` | Net short-term | Combine lines 1a–6 column (h) | dollars | irs.blank.f1040sd.2025 p.1, line 7 |
| `us.schd.l11` | Other long-term gains | Forms 4797/2439/6252/4684/6781/8824; unsupported phase 1 | dollars | irs.blank.f1040sd.2025 p.1, line 11 |
| `us.schd.l12` | Long-term pass-through | Schedule K-1 net long-term; unsupported phase 1 | dollars | irs.blank.f1040sd.2025 p.1, line 12 |
| `us.schd.l13` | Capital gain distributions | Sum supported Form 1099-DIV box 2a; do not add subsets again | dollars | irs.blank.f1040sd.2025 p.1, line 13 |
| `us.schd.l14` | Long-term carryover | Negative of `us.schd.ws.carryover.l13` | dollars | irs.blank.f1040sd.2025 p.1, line 14 |
| `us.schd.l15` | Net long-term | Combine lines 8a–14 column (h) | dollars | irs.blank.f1040sd.2025 p.1, line 15 |
| `us.schd.l16` | Combined gain/loss | `us.schd.l7` + `us.schd.l15`; positive → 1040 line 7a; zero → zero | dollars | irs.blank.f1040sd.2025 p.2, line 16 |
| `us.schd.l17` | Both gains? | Yes iff lines 15 and 16 are positive; then lines 18–20 | dollars | irs.blank.f1040sd.2025 p.2, line 17 |
| `us.schd.l18` | 28% rate gain | `us.schd.ws.rate28.l7` when required | dollars | irs.blank.f1040sd.2025 p.2, line 18 |
| `us.schd.l19` | Unrecaptured section 1250 gain | `us.schd.ws.unrecaptured1250.l18` when required | dollars | irs.blank.f1040sd.2025 p.2, line 19 |
| `us.schd.l20` | Preferential worksheet selection | If 18/19 zero or blank and not filing 4952 use QDCGT; otherwise Schedule D Tax Worksheet; skip 21/22 | dollars | irs.blank.f1040sd.2025 p.2, line 20 |
| `us.schd.l21` | Allowed capital loss | When line 16 negative: −min(abs(line16), `us.param.capital_loss.limit[status]`) → 1040 line 7a | dollars | irs.blank.f1040sd.2025 p.2, line 21 |
| `us.schd.l22` | Qualified dividends? | If line16 not positive or line17 No: qualified dividends → QDCGT; otherwise ordinary tax | dollars | irs.blank.f1040sd.2025 p.2, line 22 |
| `us.schd.ws.carryover.l1` | Prior taxable income | Prior-year Form 1040 line 15 including negative value before zero floor (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 1 |
| `us.schd.ws.carryover.l2` | Prior loss deduction | abs(prior-year Schedule D line 21) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 2 |
| `us.schd.ws.carryover.l3` | Adjusted taxable income | max(0,l1+l2) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 3 |
| `us.schd.ws.carryover.l4` | Loss used | min(l2,l3) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 4 |
| `us.schd.ws.carryover.l5` | Prior short-term loss | abs(prior-year Schedule D line 7) if loss, otherwise 0 and proceed to l9 (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 5 |
| `us.schd.ws.carryover.l6` | Prior long-term gain | max(0,prior-year Schedule D line15) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 6 |
| `us.schd.ws.carryover.l7` | Short-term absorbed | l4+l6 (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 7 |
| `us.schd.ws.carryover.l8` | Short-term carryover | max(0,l5−l7) → Schedule D line6 as loss (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 8 |
| `us.schd.ws.carryover.l9` | Prior long-term loss | abs(prior-year Schedule D line15) if loss; otherwise skip l9–l13 (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 9 |
| `us.schd.ws.carryover.l10` | Prior short-term gain | max(0,prior-year Schedule D line7) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 10 |
| `us.schd.ws.carryover.l11` | Deduction left for LT | max(0,l4−l5) (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 11 |
| `us.schd.ws.carryover.l12` | Long-term absorbed | l10+l11 (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 12 |
| `us.schd.ws.carryover.l13` | Long-term carryover | max(0,l9−l12) → Schedule D line14 as loss (unqualified l references mean this carryover worksheet) | dollars | irs.i1040sd.2025 p.10, worksheet line 13 |
| `us.schd.ws.rate28.l1` | Collectibles sales | Σ collectibles gain/loss from 8949 Part II (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 1 |
| `us.schd.ws.rate28.l2` | Section 1202 adjustment | Positive sum of 50%-exclusion amounts + 2/3 of 60%-exclusion amounts + 1/3 of 75%-exclusion amounts; zero for 100% exclusion; unsupported QSB (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 2 |
| `us.schd.ws.rate28.l3` | Other collectibles | Collectibles gain/loss from 4684 qualifying line4,6252,6781 PartII,8824; unsupported (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 3 |
| `us.schd.ws.rate28.l4` | Distributed collectibles | 1099-DIV box2d + Form2439 box1d + K-1 collectibles; only 1099-DIV supported (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 4 |
| `us.schd.ws.rate28.l5` | Long-term loss carryovers | Negative sum of Schedule D line14 loss magnitude and K-1 Form1041 box11 codeD (latter unsupported) (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 5 |
| `us.schd.ws.rate28.l6` | Short-term loss | min(0,Schedule D line7) (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 6 |
| `us.schd.ws.rate28.l7` | 28% rate gain | max(0,sum(l1..l6)) → Schedule D line18 (unqualified l references mean this rate28 worksheet) | dollars | irs.i1040sd.2025 p.11, worksheet line 7 |
| `us.schd.ws.unrecaptured1250.l1` | Smaller depreciation/gain | min(Form4797 l22,l24) by qualifying property; unsupported property computation (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 1 |
| `us.schd.ws.unrecaptured1250.l2` | Recapture | Form4797 l26g; unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 2 |
| `us.schd.ws.unrecaptured1250.l3` | Net property gain | l1−l2; sum separate property worksheet results (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 3 |
| `us.schd.ws.unrecaptured1250.l4` | Installment property gain | Remaining unrecaptured gain allocated to Form6252 current installment gain under p.12; unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 4 |
| `us.schd.ws.unrecaptured1250.l5` | Partnership/S-corp gain | K-1 unrecaptured1250 gain; unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 5 |
| `us.schd.ws.unrecaptured1250.l6` | Total property gain | l3+l4+l5 (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 6 |
| `us.schd.ws.unrecaptured1250.l7` | Limited section1231 gain | min(l6,Form4797 l7) (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 7 |
| `us.schd.ws.unrecaptured1250.l8` | Section1231 lookback | Form4797 l8 (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 8 |
| `us.schd.ws.unrecaptured1250.l9` | Net section1231 | max(0,l7−l8) (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 9 |
| `us.schd.ws.unrecaptured1250.l10` | Partnership-interest gain | Attributable section1250 gain from disposition; unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 10 |
| `us.schd.ws.unrecaptured1250.l11` | Distributed gain | Σ 1099-DIV box2b; also K-1/Form2439/1099-R linked amounts unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 11 |
| `us.schd.ws.unrecaptured1250.l12` | Other property gain | Other dispositions held >1 year not in Form4797 PartI; calculation p.13, unsupported (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 12 |
| `us.schd.ws.unrecaptured1250.l13` | Total unrecaptured gain | l9+l10+l11+l12 (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 13 |
| `us.schd.ws.unrecaptured1250.l14` | Collectibles/QSB pool | If any such gain/loss, Σ rate28 worksheet l1..l4; else zero (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 14 |
| `us.schd.ws.unrecaptured1250.l15` | Short-term loss | min(0,Schedule D line7) (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 15 |
| `us.schd.ws.unrecaptured1250.l16` | Long-term carryover | Negative Schedule D line14 loss magnitude + negative K-1 Form1041 box11 codeD (K-1 unsupported) (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 16 |
| `us.schd.ws.unrecaptured1250.l17` | Offsetting loss | max(0,−(l14+l15+l16)) (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 17 |
| `us.schd.ws.unrecaptured1250.l18` | Unrecaptured gain | max(0,l13−l17) → Schedule D line19 (unqualified l references mean this unrecaptured1250 worksheet) | dollars | irs.i1040sd.2025 p.13, worksheet line 18 |
| `us.schd.ws.tax.l1` | Taxable income | Form1040 l15; Form2555 variant unsupported (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 1 |
| `us.schd.ws.tax.l2` | Qualified dividends | Form1040 l3a (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 2 |
| `us.schd.ws.tax.l3` | Investment interest election | Form4952 l4g; unsupported (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 3 |
| `us.schd.ws.tax.l4` | Investment capital gain election | Form4952 l4e or smaller dotted-line election; unsupported (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 4 |
| `us.schd.ws.tax.l5` | Dividend election component | max(0,l3−l4) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 5 |
| `us.schd.ws.tax.l6` | Eligible qualified dividends | max(0,l2−l5) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 6 |
| `us.schd.ws.tax.l7` | Net capital gain | min(Schedule D l15,l16); see non-gain branch below (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 7 |
| `us.schd.ws.tax.l8` | Capital gain election component | min(l3,l4) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 8 |
| `us.schd.ws.tax.l9` | Eligible net capital gain | max(0,l7−l8) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 9 |
| `us.schd.ws.tax.l10` | Preferential total | l6+l9 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 10 |
| `us.schd.ws.tax.l11` | Special-rate pool | Schedule D l18+l19 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 11 |
| `us.schd.ws.tax.l12` | Special-rate portion | min(l9,l11) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 12 |
| `us.schd.ws.tax.l13` | Ordinary preferential pool | l10−l12 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 13 |
| `us.schd.ws.tax.l14` | Ordinary/special taxable income | max(0,l1−l13) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 14 |
| `us.schd.ws.tax.l15` | Zero band ceiling | `us.param.capital_gains.zero_rate_max[status]` (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 15 |
| `us.schd.ws.tax.l16` | Zero band taxable portion | min(l1,l15) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 16 |
| `us.schd.ws.tax.l17` | Non-preferential zero-band portion | min(l14,l16) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 17 |
| `us.schd.ws.tax.l18` | Ordinary taxable base | max(0,l1−l10) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 18 |
| `us.schd.ws.tax.l19` | 25% threshold | min(l1,197300 [single/mfs/hoh] or 394600 [mfj/qss]); missing dedicated parameter (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 19 |
| `us.schd.ws.tax.l20` | Income below 25% threshold | min(l14,l19) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 20 |
| `us.schd.ws.tax.l21` | Ordinary tax base | max(l18,l20) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 21 |
| `us.schd.ws.tax.l22` | Zero-rate capital income | l16−l17; if l1=l16 skip l23–l43 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 22 |
| `us.schd.ws.tax.l23` | Taxable preferential amount | min(l1,l13) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 23 |
| `us.schd.ws.tax.l24` | Zero-rate portion | l22 or 0 if blank (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 24 |
| `us.schd.ws.tax.l25` | Positive-rate preferential amount | max(0,l23−l24) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 25 |
| `us.schd.ws.tax.l26` | 15% band ceiling | `us.param.capital_gains.fifteen_rate_max[status]` (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 26 |
| `us.schd.ws.tax.l27` | Income below 15% ceiling | min(l1,l26) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 27 |
| `us.schd.ws.tax.l28` | Lower taxed income | l21+l22 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 28 |
| `us.schd.ws.tax.l29` | 15% space | max(0,l27−l28) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 29 |
| `us.schd.ws.tax.l30` | 15% income | min(l25,l29) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.15, worksheet line 30 |
| `us.schd.ws.tax.l31` | 15% tax | l30 × `us.param.capital_gains.rate_fifteen` (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 31 |
| `us.schd.ws.tax.l32` | Through 15% income | l24+l30; if l1=l32 skip l33–l43 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 32 |
| `us.schd.ws.tax.l33` | 20% income | l23−l32 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 33 |
| `us.schd.ws.tax.l34` | 20% tax | l33 × `us.param.capital_gains.rate_twenty`; if ScheduleD l19 zero skip l35–l40 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 34 |
| `us.schd.ws.tax.l35` | Unrecaptured1250 allocation | min(l9,Schedule D l19) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 35 |
| `us.schd.ws.tax.l36` | Combined allocation | l10+l21 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 36 |
| `us.schd.ws.tax.l37` | Taxable income copy | l1 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 37 |
| `us.schd.ws.tax.l38` | Excess allocation | max(0,l36−l37) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 38 |
| `us.schd.ws.tax.l39` | 25% income | max(0,l35−l38) (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 39 |
| `us.schd.ws.tax.l40` | 25% tax | l39 × 25%; if ScheduleD l18 zero skip l41–l43 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 40 |
| `us.schd.ws.tax.l41` | Already allocated income | l21+l22+l30+l33+l39 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 41 |
| `us.schd.ws.tax.l42` | 28% income | l1−l41 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 42 |
| `us.schd.ws.tax.l43` | 28% tax | l42 × 28% (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 43 |
| `us.schd.ws.tax.l44` | Ordinary-base tax | Ordinary Tax Table if l21 < `us.param.tax_table.use_table_below`, else Tax Computation Worksheet (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 44 |
| `us.schd.ws.tax.l45` | Combined tax | l31+l34+l40+l43+l44; skipped tax components =0 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 45 |
| `us.schd.ws.tax.l46` | All ordinary tax comparison | Ordinary Tax Table/Computation Worksheet tax on l1 (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 46 |
| `us.schd.ws.tax.l47` | Income tax | min(l45,l46) → `us.f1040.l16`; Form2555 variant unsupported (unqualified l references mean this tax worksheet) | dollars | irs.i1040sd.2025 p.16, worksheet line 47 |

## Conditions and edge cases

Run the incoming carryover worksheet only when prior-year Schedule D line21 is a loss and either its magnitude is smaller than the prior line16 loss magnitude or prior taxable income before the zero floor is negative; otherwise carryovers are zero (irs.i1040sd.2025 p.10).

Worksheet shorthand `lN` means the same worksheet, never Schedule D unless explicitly named. Carryover worksheet uses 2024 inputs for the 2025 return. Preserve negative taxable income rather than using only printed zero. Former joint filers allocating carryovers to separate returns need owner attribution; excluded canceled-debt attribute reductions are unsupported (irs.i1040sd.2025 p.10).

Direct 1a/8a exception excludes collectibles, ordinary debt, QOF transactions and any required correction/adjustment. Basis must be reported to IRS, boxes 1f/1g (1099-B) or 1h/1i (1099-DA) cannot show adjustments; no double reporting on 8949 (irs.i1040sd.2025 p.10).

Tax Worksheet runs if Schedule D 18/19 positive and both 15/16 are gains, or Form4952 l4g applies. The Form4952 path is unsupported in phase 1. For zero taxable income or no positive capital gain and no qualified dividends use ordinary tax selection. Preserve all printed skip branches; skipped components contribute zero, not stale amounts (irs.i1040sd.2025 pp.15–16).

Unsupported: Form2555, Form4952, K-1s, Form4797/1231/6252, casualty/theft, section1256/straddles, like-kind exchanges, QOF, QSBS/1202/1244, nonbusiness bad debts, corporate reorganizations, complex options/short-sales/hedges, canceled-debt carryover reductions. A supported 1099-DIV box2b/2d does not require pretending property depreciation is supported (irs.i1040sd.2025 pp.1–9,12–13).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.i1040sd.2025 pp.10–11, direct reporting Examples1–3 | $6,000 proceeds/$2,000 correct IRS-reported basis held3 years; second lot $5,000/$3,000; unreported basis and incorrect basis alternatives | First 8a gain $4,000; two-lot totals proceeds $11,000 basis $5,000 gain $6,000; unreported/incorrect basis cases must use 8949 |
| irs.i1040sd.2025 p.11, gain/loss/adjustment examples | (d,e,g)=(6000,2000,0),(6000,8000,0),(6000,2000,−1000) | (h)=4000,−2000,3000 |
| irs.p550.2025 p.102, capital-loss example | Joint filers $7,000 capital loss, $26,000 taxable income; alternative loss $2,000 | $3,000 deduction/$4,000 carryover; alternative $2,000 deduction/$0 carryover |
| irs.p550.2025 p.83, short-held mutual-fund examples | $20 basis, $2 capital-gain distribution, $17.50 proceeds; tax-exempt alternative $40 basis/$5 exempt dividend/$34 proceeds | First loss $2 long-term and $0.50 short-term; alternative deductible short-term loss $1; special mutual-fund holding adjustments must be supported or diagnostic |

## Changes from prior year

2025 adds Form8949 digital categories G–L to the Schedule D transfer labels; 2025 capital-gain band amounts are in existing params.toml (irs.i1040sd.2025 pp.1,15).

## Open questions

Use existing `us.param.capital_loss.limit`, `us.param.capital_gains.{rate_zero,rate_fifteen,rate_twenty,zero_rate_max,fifteen_rate_max}`, `us.param.tax_table.use_table_below` and ordinary `tax_brackets`. Missing dedicated parameters: maximum unrecaptured1250 rate25%, collectibles rate28%, worksheet l19 ordinary-bracket ceiling197300/394600, section1202 fractions if later supported. Do not alias unrelated QBI threshold merely because values coincide. Worksheet incoming carryovers are fully specified; next-year export should preserve 2025 underlying values and use next-year worksheet. Pub550 has many specialty examples beyond those transcribed here; exhaustive specialty example fixtures remain open and corresponding paths unsupported. Verification correction (2026-10-21): made the carryover worksheet entry condition explicit; its 13 arithmetic rows and all 47 tax worksheet rows were otherwise correct. All listed IRS example arithmetic was confirmed unchanged. Added the missing regular/AMT transfers below; an ordinary regular-tax amount may be reused for AMT only when the supported input scope establishes no AMT basis, carryover, investment-election or other capital-gain difference.

Form6251 transfer contract (irs.f6251.2025 p.2, lines13–15,20,27): `us.schd.ws.amt.l13` is Schedule D Tax Worksheet line13 refigured for AMT, feeding Form6251 line13; AMT Schedule D line19 feeds Form6251 line14. Form6251 line15 is min(line13 + line14, `us.schd.ws.amt.l10`). Regular-tax worksheet line14 feeds Form6251 line20 and regular-tax worksheet line21 feeds Form6251 line27. When there is no AMT capital adjustment and no Form4952, AMT worksheet lines10 and13 equal their regular-tax counterparts. Different AMT capital basis/carryovers require unsupported diagnostics until the separate AMT refiguring is implemented. QDCGT worksheet uses the smaller of Schedule D lines15 and16 only when both are gains (existing QDCGT rule), avoiding preferential treatment for net short-term gain.

Engine contract and remaining scope (independent implementation review, 2026-10-21): computation accepts normalized `us.1099-b.<n>.*` or `us.capital_sales.<n>.*` lots with substantiated proceeds/basis and explicit `short`/`long` term, `records_complete=true` and `wash_sale_reviewed=true`. Dates/descriptions are retained document metadata; the engine does not derive holding periods or independently reconstruct a brokerage basis ledger. Supported corrections are `correct_basis`, `correct_term`, omitted `selling_expenses`, and verified `wash_disallowed` with `wash_basis_transferred=true`; this confirms a separately completed taxable replacement-lot allocation and transferred holding period, not automatic wash-sale matching. Reducing a broker-reported wash loss remains unsupported because its required explanatory statement is not generated. Raw box3 values must be normalized to typed `box3.collectibles` / `box3.qof`; an unnormalized raw box3 blocks filing. Unknown Form8949/ScheduleD input rows, malformed amounts/confirmations, incomplete/inconsistent prior carryovers, and unsupported specialty fields produce diagnostics. Distribution subsets are validated even when total box2a is missing. Market-discount interest transfers once to 1040 line2b.

The current computed Form8949 output is a per-category monetary aggregate (`us.f8949.a.l2.*` through `.l.l2.*`) for ScheduleD transfers. Transaction row identifiers, printed alphabetical adjustment-code strings, attachment statements, category-specific page splitting, and populated official Form8949 PDFs are not generated by this computation module. Automatic acquisition/FIFO/average-basis elections, nondividend basis ledgers, gift/corporate-action calculations and replacement-share basis ledgers are outside implemented scope; manually substantiated ordinary basis inputs do not certify these underlying specialty calculations. Published specialty examples test diagnostics, while normalized ordinary examples test the supported arithmetic. The verifier signature covers the cited rules and listed examples, not every unrelated example in the full Pub550.

Parameter implementation: `capital-params.toml` supplies the separately cited collectibles 28% rate and worksheet line19 ordinary-bracket ceilings; the existing `Params.capital_gains.rate_twenty_five` supplies the 25% rate. The missing-parameter discussion above is the preimplementation audit; those three supported values are now implemented. Section1202 fractions remain unused and unsupported. The engine also exposes `us.schd.ws.next_carryover.l8` / `.l13` from current signed taxable income before zero-floor and current Schedule D values, using the printed carryover worksheet arithmetic; a TY2026 importer must still verify its own final instructions.

- Independent integration audit (Codex second agent, 2026-10-22): all 47 tax worksheet rows and four skip branches, all 13 carryover rows/entry condition, distribution-only 28%/1250 worksheets, QDCGT transfer and Form 6251 lines 13-15/20/27 were rechecked against cached i1040sd pp.10-11,13,15-16, f6251 p.2 and i6251 p.13. Corrected premature per-lot rounding on direct lines 1a/8a: aggregate original cents, round proceeds/basis columns, then subtract the printed columns for gain (i1040gi p.23). Added fractional-dollar regressions. This audit does not extend the earlier verifier scope to unrelated Pub 550 examples or printed Form 8949 rows.
