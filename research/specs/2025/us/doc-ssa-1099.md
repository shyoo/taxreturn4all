# Source document: SSA-1099 — TY2025

| | |
|---|---|
| Form | `docssa1099` |
| Sources | `irs.p915.2025`, `irs.i1040gi.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex implementation reviewer, 2026-10-21 — every box against cached Pub915 pp.20-22 proof form; examples cross-checked with SS worksheet review; scope limitations below |
| Scope | All boxes; ordinary net benefits and withholding. Lump-sum election and repayment-credit methods unsupported. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.ssa-1099.*.box1` | PII text | Name | irs.p915.2025 pp.20–22, box 1 |
| `us.ssa-1099.*.box2` | PII identifier | Beneficiary SSN | irs.p915.2025 pp.20–22, box 2 |
| `us.ssa-1099.*.box3` | Money | Benefits paid | irs.p915.2025 pp.20–22, box 3 |
| `us.ssa-1099.*.box4` | Money | Benefits repaid | irs.p915.2025 pp.20–22, box 4 |
| `us.ssa-1099.*.box5` | Money signed | Net benefits | irs.p915.2025 pp.20–22, box 5 |
| `us.ssa-1099.*.box6` | Money | Voluntary federal withholding | irs.p915.2025 pp.20–22, box 6 |
| `us.ssa-1099.*.box7` | PII text | Address | irs.p915.2025 pp.20–22, box 7 |
| `us.ssa-1099.*.box8` | PII identifier | Claim number | irs.p915.2025 pp.20–22, box 8 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.ssa-1099.<n>.box1` | Name | `us.ssa-1099.<n>.box1` → Beneficiary association; not necessarily recipient parent income | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 1 |
| `us.ssa-1099.<n>.box2` | Beneficiary SSN | `us.ssa-1099.<n>.box2` → Beneficiary identity only | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 2 |
| `us.ssa-1099.<n>.box3` | Benefits paid | `us.ssa-1099.<n>.box3` → Reconcile box 5; Medicare/premiums already included; do not substitute bank deposits | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 3 |
| `us.ssa-1099.<n>.box4` | Benefits repaid | `us.ssa-1099.<n>.box4` → Reconcile box 5; net negative aggregate triggers repayment review | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 4 |
| `us.ssa-1099.<n>.box5` | Net benefits | `us.ssa-1099.<n>.box5` → Sum correct beneficiary values →1040 l6a and SocialSecurity worksheet | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 5 |
| `us.ssa-1099.<n>.box6` | Voluntary federal withholding | `us.ssa-1099.<n>.box6` → us.f1040.l25b, even if no benefits taxable | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 6 |
| `us.ssa-1099.<n>.box7` | Address | `us.ssa-1099.<n>.box7` → Identity metadata only | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 7 |
| `us.ssa-1099.<n>.box8` | Claim number | `us.ssa-1099.<n>.box8` → SSA correspondence metadata only | preserve source; dollars at return line | irs.p915.2025 pp.20–22, box 8 |

## Conditions and edge cases

The retrieved Pub 915 appendix illustrates2025 SSA1099-SM (1-2026) and warns proof copies may differ slightly from received statements. The statement is retained, not returned toSSA/IRS (irs.p915.2025 p.20).

Description of box 3 contains actual paid amount, Medicare premiums, workers-compensation offsets, withholding/levies, attorney fees and adjustments; preserve these as `us.ssa-1099.<n>.box3.<item>` supporting facts. Qualified medical premiums can supply ScheduleA medical expenses subject to no-double-counting. Do not subtract them again from box 5. Prior-year payments identified by an asterisk and year breakdown trigger lump-sum election review (irs.p915.2025 pp.20–21).

Box4 description supplies prior-benefit repayments/adjustments under `us.ssa-1099.<n>.box4.<item>`; aggregate net benefits across the same beneficiary's statements and both spouses if joint. Negative aggregate means no taxable current benefits; section1341 repayment deduction/credit is unsupported (irs.p915.2025 pp.15,22).

Benefits paid to a parent for a child belong to the child. SSI is not SocialSecurity taxable benefits. Nonresident SSA1042-S, terrorist-attack disability exclusions, treaty relief and lump-sum elections require unsupported diagnostics (irs.p915.2025 pp.3–4,11–15,21).

Parameters: no direct box-mapping parameters; SS worksheet constants are missing in ss-benefits.md. Medical floor reuses `us.param.medical.agi_floor_rate`. Identity fields are `pii=true`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.p915.2025 p.7, Example1 | Box5=$5,980; pension $18,600; wages $9,400; interest $990 | 1040 l6a=$5,980; taxable l6b=$2,990 |
| irs.p915.2025 p.15, joint netting | Box5 on joint spouses statements $3,000 and ($500) | Use combined benefits $2,500 |
| irs.p915.2025 p.10, Example4 | MFS lived together; benefits $4,000; wages $8,000 | l6a=$4,000,l6b=$3,400 |
| irs.p915.2025 p.5, repayment example | Benefits2025 $2,700; repay $500 of 2024 benefits | box 3=$2,700;box 4=$500;box 5=$2,200 |

## Changes from prior year

2025 source edition explicitly labels benefits paid/repaid in 2025; avoid importing2026 benefit statements into this tax year (irs.p915.2025 p.20).

## Open questions

Need independent review of proof-form variations noted by Pub 915 p.20. Net-negative benefits and prior-year lump sums require additional historical computations before support. Other missing parameters/unsupported paths are documented in ss-benefits.md.

### Implementation verification, 2026-10-21

Box5 is the net-benefit amount; Medicare premiums and voluntary withholding must not reduce it again. Box6 withholding now transfers to 1040 line25b independently of taxable benefits. Combined negative benefits emit a repayment-credit unsupported diagnostic, and prior-year lump sums/treaty/excluded-benefit methods remain unsupported. Only taxpayer/spouse owners are admitted; child benefits belong on the child return. The proof-form warning is retained and does not certify unexamined external form variants.

All mappings preserve original box facts and cents; derived destination lines round to dollars. Identity/account boxes remain outside the public computation interview. Source hashes passed `cargo xtask fetch-sources` (123 sources). Five new `documents-*.toml` synthetic fixtures document their arithmetic and exercise the real CLI; mapping tests cover inclusion, withholding, basis ledgers, exceptional-code diagnostics and incremental recomputation. This signature certifies the checks stated above; it does not certify deferred upstream calculations.
