# Pennsylvania Resident Personal Income Tax (Form PA-40 & Schedule SP) — TY2026

| | |
|---|---|
| Form | `pa40` (`primary_form() = "pa40"`, supported by `pa40sp` Schedule SP Tax Forgiveness) |
| Sources | **2026 Primary:** `pa-dor.pa40es.2026`, `pa-dor.rev413i.2026`, `pa-dor.rev414i.2026`, `pa-dor.pit-guide-overview.2026`, `pa-dor.pit-guide-forgiveness.2026`, `pa-dor.wptc.2026`<br>**Baseline Structural Reference (pending 2026 Form PA-40 / PA-40 IN release):** `pa-dor.pa40in.2025`, `pa-dor.pa40.2025`, `pa-dor.pa40-schsp.2025` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year resident monetary core: 8 enumerated classes of PA gross/net income (`PA-40` Lines 1c–8) with **strict non-offsetting loss isolation** (`Line 9` sums only positive class amounts; no cross-class loss offset, no spousal loss offset, `$0` standard deduction, `$0` personal exemptions), U.S. government obligation interest exemption, Social Security & eligible retirement (`Code 7` / `Code 3`/`4` / military / civil service) exemption, mutual fund capital gain distributions classified as Line 3 Dividends, **flat `3.07%` tax (`Line 12`)**, Schedule SP Tax Forgiveness Credit (`Line 21`, Tables 1 & 2), PA withholding (`Line 13`), and summary nodes (`pa.summary.*`). Explicit `Unsupported` boundaries: nonresident/part-year returns, **Working Pennsylvanians Tax Credit (`pa.wptc`, triggered when `us.f1040.l27a > $0`)**, Resident Credit (`Schedule G-L`, `pa.other_state_credit`), `Schedule UE` employee expenses, `Schedule O` 529/ABLE deductions, `Schedule DC` dependent care credit, early retirement `Code 1`/`2` without cost-recovery basis, PA-specific depreciation/basis overrides, local EIT/LST (`pa.local_tax_applicable` informational), and paper PDF export until 2026 PA-40 forms ship. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `pa.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `pa-dor.rev413i.2026` p. 1 |
| `pa.estimated_payments` | Money | 2026 PA-40 ES installment payments + 2025 overpayment applied | `pa-dor.pa40es.2026`; `pa-dor.rev414i.2026` |
| `pa.other_state_credit_claimed` | Bool | Whether claiming Resident Credit (`Schedule G-L`) | `pa-dor.rev414i.2026` Line 3 |
| `pa.local_tax_applicable` | Bool | Informational flag for local PA Earned Income Tax / LST (filed locally, not on PA-40) | `register_tier1_resident_interview` |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (`hoh`/`qss` file Single `S` on PA-40) | `pa-dor.pa40in.2025` baseline |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent on another person's federal return (disqualifies Schedule SP unless parent qualifies) | `pa-dor.pit-guide-forgiveness.2026` |
| `us.dependents.count`, `us.person.*.relationship` | Integer / Enum | Dependent children for Schedule SP Section II (dependent children only; no adult dependents) | `pa-dor.pit-guide-forgiveness.2026` |
| `us.w2.*.box1`, `.box15`, `.box16`, `.box17` | Money / Text | W-2 wages (`box16` if `box15 == "PA"`, else `box1` + employee 401k/403b/457 deferrals) and PA tax withheld (`box17`) | `pa-dor.pa40in.2025` baseline |
| `us.1099-int.*.box1`, `.box3` | Money | Interest (`box1` taxable; `box3` U.S. Treasury exempt from PA Line 2, included in Schedule SP Line 2) | `pa-dor.pa40in.2025` baseline |
| `us.1099-div.*.box1a`, `.box2a` | Money | Ordinary dividends + mutual fund capital gains distributions (both taxed on PA Line 3) | `pa-dor.pa40in.2025` baseline |
| `us.schd.l16`, `us.capital_sales.*` | Money | Net gain/loss from disposition of property (PA Line 5; no `$3,000` offset; no carryover) | `pa-dor.pa40in.2025` baseline |
| `us.1099-r.*.box2a`, `.box7` | Money / Text | Retirement distributions (`Code 7`/`3`/`4` exempt; `Code 1`/`2` without basis -> `Unsupported`) | `pa-dor.pa40in.2025` baseline |
| `us.f1040.l6b` | Money | Social Security benefits (100% exempt from PA tax and Schedule SP Eligibility Income) | `pa-dor.pa40in.2025` baseline |
| `us.f1040.l27a` | Money | Federal EITC (triggers `pa.wptc` `Unsupported` boundary if `> $0` without opt-out) | `pa-dor.wptc.2026` |
| `pa.sp.*` / `pa.use_tax` / `pa.unsupported.*` | Any / Money | Schedule SP nontaxable eligibility income, PA consumer use tax (default `$0`), boundary markers | `pa-dor.pit-guide-forgiveness.2026`; `pa-dor.pa40.2025` |

## Lines

All dollar amounts round to the nearest whole dollar (`ROUND_HALF_UP`).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pa.pa40.l1a` / `l1b` / `l1c` | Net compensation | `l1a` = PA-taxable compensation, `l1b = $0` (`Schedule UE` `Unsupported`), `l1c = l1a - l1b` | dollars | `pa-dor.pit-guide-overview.2026`; `pa-dor.pa40in.2025` |
| `pa.pa40.l2` | Interest income | $\sum \text{us.1099-int.*.box1} + \text{non-PA muni}$ (excludes `box3` U.S. obligations & PA muni) | dollars | `pa-dor.pit-guide-overview.2026` |
| `pa.pa40.l3` | Dividends & cap gain dist. | $\sum \text{us.1099-div.*.box1a} + \sum \text{us.1099-div.*.box2a}$ (excludes U.S./PA exempt-int div) | dollars | `pa-dor.pa40in.2025` baseline |
| `pa.pa40.l4`..`l8` | Business/Prop/Rents/Estates/Gambling | Class-isolated net income/loss (`l4` Sch C/F, `l5` Sch D, `l6` Sch E, `l7` Sch J, `l8` Sch T) | dollars | `pa-dor.pit-guide-overview.2026`; `pa-dor.rev413i.2026` p. 1 |
| `pa.pa40.l9` | Total PA taxable income | $\sum_{c \in \{1c,2,3,4,5,6,7,8\}} \max(0, c)$. **Losses NEVER offset other classes or across spouses.** | dollars | `pa-dor.pit-guide-overview.2026` |
| `pa.pa40.l10` / `l11` | Other deductions & Adjusted Taxable Income | `l10 = $0` (`Schedule O` `Unsupported`), `l11 = max(0, l9 - l10)` | dollars | `pa-dor.pa40in.2025` baseline |
| `pa.pa40.l12` | PA tax liability | `round_dollars(pa.pa40.l11 * 3.07%)` (`0.0307`) | dollars | `pa-dor.rev413i.2026` p. 1; `pa-dor.rev414i.2026` Line 2; `pa-dor.pit-guide-overview.2026` |
| `pa.pa40.l13` / `l18` | Withholding & estimated payments | `l13 = Σ PA W-2/1099 withholding`, `l18 = pa.estimated_payments` | dollars | `pa-dor.rev414i.2026` |
| `pa.pa40.l19b` | Dependent children (`Schedule SP`) | Count of federal dependent children (excludes adult dependents) | integer | `pa-dor.pit-guide-forgiveness.2026` |
| `pa.pa40sp.l11` / `pa.pa40.l20` | Total eligibility income (`Schedule SP`) | `l9` + `us.f1040.l2a` + nontaxable interest (`box3` U.S. Treasury / `box8` OID) + nontaxable SP lines (excludes SS/RR/eligible pensions) | dollars | `pa-dor.pit-guide-forgiveness.2026` |
| `pa.pa40sp.l15` / `pa.pa40.l21` | Tax forgiveness % & credit | Lookup Table 1 (unmarried) / Table 2 (married) using `l19b` and `l20`; `l21 = round_dollars((l12 - l22) * l15)` | dollars | `pa-dor.pit-guide-forgiveness.2026`; `pa-dor.rev414i.2026` Line 5 |
| `pa.pa40.l22` / `l23` / `l25` | Resident Credit, Sch DC & Use Tax | `l22 = $0` (`Unsupported` if `pa.other_state_credit_claimed`); `l23 = $0` (`Schedule DC` `Unsupported`); `l25 = pa.use_tax` | dollars | `pa-dor.rev414i.2026` Lines 3, 6 |
| `pa.pa40.l24` / `l26` / `l29` | Total payments, Tax due, Overpayment | `l24 = l13 + l18 + l21 + l22 + l23`, `l26 = max(0, l12 + l25 - l24)`, `l29 = max(0, l24 - l12 - l25)` | dollars | `pa-dor.pa40.2025` baseline |
| `pa.summary.agi` | Summary PA taxable income | `pa.pa40.l9` | dollars | `StateSummaryConfig` |
| `pa.summary.total_tax` | Summary total tax | `max(0, l12 - l21 - l22 - l23) + l25` | dollars | `StateSummaryConfig` |
| `pa.summary.refund_or_owed` | Summary refund (+) or owed (-) | `pa.pa40.l24 - (pa.pa40.l12 + pa.pa40.l25)` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **No Standard Deduction, No Exemptions, No Cross-Class/Spousal Loss Offset (`pa-dor.pit-guide-overview.2026`):** PA allows `$0` standard deduction and `$0` personal exemptions; losses in one income class cannot offset positive income in another class or across spouses.
2. **Schedule SP Tax Forgiveness (`pa-dor.pit-guide-forgiveness.2026`):**
   - Table 1 (Unmarried/Separated/Deceased): `$6,500` base + `$9,500` per dependent child for `100%` forgiveness; reduces `10%` per `$250` step (`$6,501–$6,750` = `90%`, `$6,751–$7,000` = `80%`, ..., `$8,501–$8,750` = `10%`).
   - Table 2 (Married, joint or separate): `$13,000` combined spousal eligibility income base + `$9,500` per dependent child for `100%` forgiveness; reduces `10%` per `$250` step.
3. **Working Pennsylvanians Tax Credit (`pa-dor.wptc.2026`) — Explicit `Unsupported` Boundary:**
   - Pennsylvania enacted a refundable state Earned Income Tax Credit equal to **`10%`** of the taxpayer's federal EITC (`us.f1040.l27a`). Because 2026 Form PA-40 line instructions and the 2026 maximum dollar cap are not yet published, Tier 1 MUST emit `Diagnostic::unsupported` (`pa.wptc`) whenever `us.f1040.l27a > $0` (unless explicitly opted out).
4. **Other Explicit `Unsupported` Boundaries:** `pa.residency != "full_year_resident"`, `pa.other_state_credit_claimed`, `Schedule UE`/`O`/`DC`, `1099-R Code 1/2` without basis, nonconforming Schedules C/E, and paper PDF export (`pa.pdf_2026_unavailable`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`pa-single-w2`) | Single PA resident, W-2 `$70,000`, PA wh `$2,149` | `l1c = 70000`, `l9 = 70000`, `l12 = 2149` (`70000 * 3.07%`), `pa.summary.total_tax = 2149`, `refund_or_owed = 0` |
| Synthetic TY2026 Schedule SP (`pa-senior-retirement-forgiveness`) | Single age 68, W-2 `$7,000` (PA wh `$215`), 1099-R Code 7 `$25,000`, SSA-1099 `$20,000` | `l9 = 7000`, `l12 = 215`, `pa.pa40sp.l11 = 7000`, `l21 = 172` (`80%` SP), `pa.summary.total_tax = 43`, `refund_or_owed = 172` |
| Synthetic TY2026 Loss Isolation (`pa-investor-loss-isolation`) | Single, W-2 `$80,000` (PA wh `$2,500`), 1099-INT box1 `$2,000` + box3 `$3,000`, 1099-DIV `$4,000`, cap loss `-$10,000` | `l2 = 2000`, `l3 = 4000`, `l5 = -10000`, `l9 = 86000` (loss isolated!), `l12 = 2640` (`86000 * 3.07% = 2640.20 -> 2640`), `refund_or_owed = -140` |
| Synthetic TY2026 WPTC Boundary (`pa-wptc-boundary`) | Single PA resident, W-2 `$18,000`, `us.f1040.l27a > $0` | Emits `Diagnostic::unsupported` (`expected_unsupported = ["pa.wptc"]`) |

## Changes from prior year

- **Estimated Tax Threshold (`pa-dor.rev413i.2026` p. 1):** Income not subject to withholding threshold for required estimated payments increased from `$11,000` (TY2025) to **`$14,000`** (`$430` tax) for TY2026.
- **Working Pennsylvanians Tax Credit (`pa-dor.wptc.2026`):** Enacted Nov. 12, 2025 (`10%` of federal EITC); guarded as `Unsupported` (`pa.wptc`) when `us.f1040.l27a > $0` pending 2026 PA-40 instructions.
- **Tax Rate & Schedule SP (`pa-dor.rev413i.2026`, `pa-dor.pit-guide-forgiveness.2026`):** Flat `3.07%` rate and Schedule SP Tables 1 & 2 (`$6,500`/`$13,000` + `$9,500`/dep) remain unchanged.

## Open questions

- **2026 `PA-40` & `PA-40 IN` Publication:** Confirm exact 2026 `PA-40` line number for Working Pennsylvanians Tax Credit and updated 2026 PA ABLE / 529 deduction limits once `2026_pa-40in.pdf` releases.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter pa-2026`: verified 6/6 pinned sources (`pa-dor.pa40es.2026`, `pa-dor.rev413i.2026`, `pa-dor.rev414i.2026`, `pa-dor.pit-guide-overview.2026`, `pa-dor.pit-guide-forgiveness.2026`, `pa-dor.wptc.2026`).
  - Audited cached sources directly: confirmed **`3.07%`** flat rate (`REV-413 (I)` p. 1, `REV-414 (I)` Line 2), 8 non-offsetting income classes, `$14,000` / `$430` TY2026 estimated-payment threshold (`REV-413 (I)` p. 1), Schedule SP Tables 1 & 2 (`$6,500`/`$13,000` + `$9,500` per dependent child, `$250` / `10%` steps), and Working Pennsylvanians Tax Credit (`10%` of federal EITC; `pa.wptc` `Unsupported` boundary when `us.f1040.l27a > $0`).
  - Cross-checked `crates/t4a-states-2025/src/pa.rs` & `params/pa.toml`: aligned `pa40` `primary_form()`, `pa.pa40sp.l11` (`us.f1040.l2a`), `pa.pa40.l23`, explicit `pa.summary.{agi,total_tax,refund_or_owed}` rows, and Z3-compatible `[flat_tax]` (`over = "0"`, `rate = "3.07"`).
  - Recomputed all 3 numeric worked examples (`pa-single-w2`, `pa-senior-retirement-forgiveness`, `pa-investor-loss-isolation`) in Python `Decimal` (`ROUND_HALF_UP`): exact match.
