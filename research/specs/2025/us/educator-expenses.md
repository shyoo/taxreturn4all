# Educator Expenses (Schedule 1, line 11) — TY2025

| | |
|---|---|
| Form | `sch1` line 11 |
| Sources | `irs.i1040gi.2025`, `irs.rp-24-40.2024`, `irs.f1040s1.2025`, `irs.p505.2026` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Gemini (2026-10-21) — verified  limit ( MFJ, max  each), 900-hour requirement, qualified expense categories and reductions against cached irs.i1040gi.2025 p.93, irs.f1040s1.2025, and irs.rp-24-40.2024 §2.13 |
| Scope | Supported: the above-the-line deduction for eligible educators (each spouse capped separately). Not modeled: the excess over the cap as an itemized deduction (none exists for 2025 employees; see Open questions). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.<p>.educator.eligible` | Bool | K-12 teacher, instructor, counselor, principal, or aide who worked in a school ≥ 900 hours during a school year (`<p>` = `taxpayer` / `spouse`) | i1040gi (2025) p.93, Line 11 |
| `us.<p>.educator.expenses` | Money | Qualified expenses paid in 2025: professional development courses; books, supplies, equipment (incl. computer equipment, software and services) and other classroom materials; PPE / disinfectant | i1040gi (2025) p.93, Line 11 |
| `us.<p>.educator.reductions` | Money | Excludable series EE/I bond interest (Form 8815), nontaxable QTP earnings or distributions, nontaxable Coverdell ESA earnings, reimbursements not in W-2 box 1 | i1040gi (2025) p.93, Line 11 ("You must reduce your qualified expenses ...") |
| `us.filing_status` | Enum | | i1040gi (2025) p.93, Line 11 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch1.ws.educator.<p>` | Per-person allowable amount | if `eligible`: min(max(0, `expenses` − `reductions`), `us.param.educator_expense.max_per_educator`); else 0 | dollars | i1040gi (2025) p.93, Line 11; Rev. Proc. 2024-40 §2.13 (p.11) |
| `us.sch1.l11` | Educator expenses | `ws.educator.taxpayer` + (if MFJ) `ws.educator.spouse` | dollars | f1040s1 (2025) line 11; i1040gi (2025) p.93, Line 11 |

## Conditions and edge cases

- Limit $300; MFJ with both spouses eligible: up to $600 total, but neither spouse may deduct more
  than $300 of their own expenses — i1040gi (2025) p.93, Line 11. One spouse's unused limit can't
  absorb the other's excess.
- For filing statuses other than MFJ only the taxpayer's own amount counts.
- Excluded: home-schooling expenses; nonathletic supplies for health or physical education courses
  — i1040gi (2025) p.93, Line 11; Rev. Proc. 2024-40 §2.13 (p.11).
- "Ordinary" (common and accepted in the educational field) and "necessary" (helpful and
  appropriate; need not be required) — i1040gi (2025) p.93. The engine asks the user to confirm
  each expense category; no computation depends on it.
- Line 11 feeds the student loan interest worksheet line 3 and AGI.

## Worked examples (become tests)

The 2025 Form 1040 instructions contain no numeric example for line 11. The rows below apply the
p.93 rule directly (labelled synthetic).

| Source | Inputs | Expected |
|---|---|---|
| Synthetic, i1040gi (2025) p.93 rule | Single eligible educator, expenses $425 | `us.sch1.l11` = 300 |
| Synthetic, i1040gi (2025) p.93 rule | MFJ, both eligible; taxpayer $450, spouse $120 | 300 + 120 = 420 |
| Synthetic, i1040gi (2025) p.93 rule | MFJ, taxpayer eligible $250, spouse not eligible $200 | 250 |
| Synthetic, i1040gi (2025) p.93 reductions | Single eligible, expenses $350, $100 reimbursed outside W-2 box 1 | 250 |

## Changes from prior year

- Amount remains $300 for 2025 — Rev. Proc. 2024-40 §2.13 (p.11). No P.L. 119-21 change found in
  the 2025 Schedule 1 instructions for line 11 (i1040gi (2025) p.93). The 2024 amount was not
  re-read here.

## Open questions

1. **Parameter missing:** params.toml has no `[educator_expense]` group. Add
   `max_per_educator = "300"` with source "Rev. Proc. 2024-40 §2.13 (p.11); i1040gi (2025) p.93,
   Line 11". The MFJ $600 is 2 × the per-person cap, not a separate parameter.
2. **P.L. 119-21 and itemized educator expenses.** Pub 505 (2026) p.2 (What's New for 2026)
   says that **beginning in 2026** an eligible educator may also take an itemized deduction on
   Schedule A after the Schedule 1 deduction. It is a TY2026 matter, not in scope for TY2025; the
   statute section was not read.
3. sch1.md's two educator "worked examples" are attributed to i1040gi (2025) p.94, which has no
   such examples (line 11 is on p.93 and contains none). That spec should relabel them synthetic.
4. **Verification audit:** Verified that 2025 Form 1040 instructions p.93 contains no numeric examples (synthetic examples retained as tests); confirmed  per-educator cap matches Rev. Proc. 2024-40 §2.13.
