# Schedule K-1 (Forms 1065, 1120-S, and 1041) & Schedule E Parts II–III — TY2026

**Status**: verified (independent review, 2026-12-02)

| | |
|---|---|
| Form | `us.k1` (Schedule K-1 pass-through intake for Form 1065 Partnership, Form 1120-S S Corporation, and Form 1041 Estate/Trust; up to `5` instances `us.k1.{0..4}.*`), feeding `Schedule E Parts I–III` (`us.sche.l23b..l26` for 1065/1120-S royalties, `us.sche.l29a_h, l29a_k, l29b_g, l29b_i, l30..l37`, `us.sche.l41`), `Schedule B` / `Form 1040` (`l2a`, `l2b`, `l3a`, `l3b`), `Schedule D` (`l5`, `l12`), `Schedule SE` (`l4a`), `Form 8995 / 8995-A` (`l4`, `l6`, `l15`; `f8995a.l2..l41`), `Form 461` (`l5`), and `Form 8960` (`l12`) |
| Sources | **2026 IRS Drafts:** `irs.dft.f1040se.2026` (Schedule E pp. 1–3, PDF pp. 2–4), `irs.dft.i1065sk1.2026` (pp. 14–22, 24, 29–30, 35–36), `irs.dft.i1120ssk.2026` (pp. 6–10, 15, 17–18, 21), `irs.dft.i1041sk1.2026` (pp. 2–4), `irs.dft.f8995a.2026` (pp. 1–2), `irs.dft.i8995a.2026` (pp. 2–10), `irs.dft.f461.2026` (p. 1)<br>**Baseline / Statutory:** `irs.i1065sk1.2025`, `irs.i1120ssk.2025`, `irs.i1041sk1.2025`, `irs.i1040se.2025` (pp. 8–11), `irs.i8960.2025` (pp. 8, 13), `irs.rp-25-32.2025 § 4.26`, `congress.pl119-21.2025 § 70105` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Individual Form 1040 filers receiving up to 5 domestic non-PTP Schedules K-1 (`1065`, `1120-S`, `1041`) reporting ordinary business income/loss, net rental real estate & other rental income/loss, 1065 guaranteed payments, royalties / 1041 other portfolio income, interest, tax-exempt interest, ordinary & qualified dividends, net ST & LT capital gain/loss, 1065 Box 14A net SE earnings, § 199A QBI items (including REIT dividends and TY2026 `$400` § 199A(i) active QBI minimum), and passive / portfolio Form 8960 NII. **Explicitly `Unsupported`:** Publicly Traded Partnerships (PTPs), § 179 deductions, § 1231 gains/losses, 28% collectibles / unrecaptured § 1250 gains, foreign partnerships / K-2 / K-3 / foreign taxes paid, AMT adjustment items, unreimbursed partnership expenses, net passive K-1 loss exceeding aggregate passive K-1 income (Form 8582 K-1 allocation), `1065`/`1120-S` allowed losses without `basis_at_risk_confirmed = true`, and non-zero `1041` Box 14H / `1065` Box 20Y / `1120-S` Box 17U NIIT adjustments. |

## Inputs (`us.k1.{i}.*`, `i = 0..4`)

All dollar amounts round to whole dollars (`ROUND_HALF_UP`). Page citations to draft instructions refer to printed page numbers (with PDF page = printed + 1 where a draft cover page is present).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.k1.{i}.entity_type` | Enum | `"1065"`, `"1120s"`, or `"1041"` (required when any amount on slot `i` is non-zero) | `irs.dft.f1040se.2026` p. 2 (PDF p. 3) |
| `us.k1.{i}.entity_name` | Text | Entity / estate / trust name | `irs.dft.f1040se.2026` p. 2 (PDF p. 3) |
| `us.k1.{i}.ein` | Text | Entity EIN | `irs.dft.f1040se.2026` p. 2 (PDF p. 3) |
| `us.k1.{i}.owner` | Enum | `"taxpayer"` (default) or `"spouse"` (used for 1065 Box 14A Schedule SE split) | `irs.dft.i1065sk1.2026` p. 21 (PDF p. 22) |
| `us.k1.{i}.materially_participated` | Bool | True if taxpayer materially participated under § 469(h) (`ordinary_income` enters Schedule E nonpassive cols `i`/`k` or `e`/`f`, and eligible for § 199A(i) `$400` active QBI minimum when `!passive`) | `irs.dft.i1065sk1.2026` p. 14; `irs.dft.i8995a.2026` p. 7; `congress.pl119-21.2025 § 70105` |
| `us.k1.{i}.is_passive` | Bool | Optional explicit override of passive classification; defaults to `!materially_participated` | `irs.dft.f1040se.2026` p. 2 (PDF p. 3) |
| `us.k1.{i}.basis_at_risk_confirmed` | Bool | Taxpayer confirms adequate basis (§§ 704(d)/1366(d)) and at-risk (§ 465) amount for any allowed `1065`/`1120s` loss (nonpassive, allowed passive, or capital loss) | `irs.dft.f1040se.2026` p. 2; `irs.dft.i1065sk1.2026` p. 14; `irs.dft.i1120ssk.2026` p. 6 |
| `us.k1.{i}.ordinary_income` | Money | `1065` Box 1 / `1120-S` Box 1 / `1041` Box 6 ordinary business income or (loss) | `irs.dft.i1065sk1.2026` p. 14; `irs.dft.i1120ssk.2026` p. 6; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.net_rental_real_estate` | Money | `1065` Box 2 / `1120-S` Box 2 / `1041` Box 7 (always passive in core scope; RE prof remains `Unsupported`) | `irs.dft.i1065sk1.2026` p. 14; `irs.dft.i1120ssk.2026` pp. 6–7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.other_rental_income` | Money | `1065` Box 3 / `1120-S` Box 3 / `1041` Box 8 (passive per instructions) | `irs.dft.i1065sk1.2026` pp. 14–15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.guaranteed_payments` | Money | `1065` Box 4c (4a services + 4b capital); always nonpassive `col (k)` on Schedule E Line 28 and excluded from QBI (§ 199A(c)(4)(B)). `Error` if non-zero on `1120s` or `1041`, or `< $0` on `1065`. | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i8995a.2026` p. 3 |
| `us.k1.{i}.royalties` | Money | `1065` Box 7 / `1120-S` Box 6 royalties (Schedule E Part I Line 4, `us.sche.l23b` -> `l24` -> `l26` -> `l41`; `Error` if `< $0`) or `1041` Box 5 other portfolio/nonbusiness/IRD income (Schedule E Part III Line 33 `col (f)`, or `col (e)` if negative) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.interest` | Money | `1065` Box 5 / `1120-S` Box 4 / `1041` Box 1 taxable interest (`us.schb.l2` -> `us.f1040.l2b`; `Error` if `< $0`) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.tax_exempt_interest` | Money | `1065` Box 18A / `1120-S` Box 16A / `1041` Box 14A (`us.f1040.l2a`; `Error` if `< $0`). Note: `1041` Box 14A appears on Schedule K-1 (Form 1041) p. 2 summary / `Instructions for Form 1041` (`i1041sk1` beneficiary notes start Box 14 at Code C). | `irs.dft.i1065sk1.2026` p. 24; `irs.dft.i1120ssk.2026` p. 15 |
| `us.k1.{i}.ordinary_dividends` | Money | `1065` Box 6a / `1120-S` Box 5a / `1041` Box 2a (`us.schb.l5` -> `us.f1040.l3b`; `Error` if `< $0`) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.qualified_dividends` | Money | `1065` Box 6b / `1120-S` Box 5b / `1041` Box 2b (`us.f1040.l3a`; `Error` if `< $0` or `> ordinary_dividends`) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.st_cap_gain` | Money | `1065` Box 8 / `1120-S` Box 7 / `1041` Box 3 (`us.schd.l5` -> `us.schd.l7`) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.lt_cap_gain` | Money | `1065` Box 9a / `1120-S` Box 8a / `1041` Box 4a (`us.schd.l12` -> `us.schd.l15`) | `irs.dft.i1065sk1.2026` p. 15; `irs.dft.i1120ssk.2026` p. 7; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.se_earnings` | Money | `1065` Box 14 Code A net SE earnings (loss) before `0.9235` factor (`Schedule SE Line 2` -> `us.schse.{owner}.l4a`). `Error` if non-zero for `1120s` or `1041`. | `irs.dft.i1065sk1.2026` pp. 21–22 |
| `us.k1.{i}.qbi_income` | Money | `1065` Box 20Z / `1120-S` Box 17V / `1041` Box 14I net QBI from this pass-through (defaults `$0`; explicit input required for § 199A QBI, already net of any allocable partner-level § 164(f) 1/2 SE tax deduction per `i8995a` p. 3 and excluding guaranteed payments per § 199A(c)(4)(B)) | `irs.dft.i1065sk1.2026` pp. 29–30; `irs.dft.i1120ssk.2026` pp. 17–18; `irs.dft.i1041sk1.2026` p. 4; `irs.dft.i8995a.2026` p. 3 |
| `us.k1.{i}.qbi_w2_wages` | Money | § 199A allocable W-2 wages (`Form 8995-A Line 4`) | `irs.dft.i8995a.2026` pp. 6, 8 |
| `us.k1.{i}.qbi_ubia` | Money | § 199A allocable UBIA of qualified property (`Form 8995-A Line 7`) | `irs.dft.i8995a.2026` pp. 6, 8 |
| `us.k1.{i}.qbi_is_sstb` | Bool | True if pass-through trade/business is an SSTB (`Schedule A (Form 8995-A)`) | `irs.dft.i8995a.2026` pp. 2–3, 6 |
| `us.k1.{i}.reit_dividends` | Money | § 199A qualified REIT dividends (`Form 8995 Line 6` / `Form 8995-A Line 28`) | `irs.dft.i1041sk1.2026` p. 4; `irs.dft.i8995a.2026` pp. 5, 7 |
| `us.k1.{i}.niit_adjustment` | Money | `1041` Box 14H (`Form 8960 Line 7` & potential Line 13 MAGI adjustment) / `1065` Box 20Y / `1120-S` Box 17U supplemental § 1411 NII adjustment (`Unsupported` if `!= 0`) | `irs.dft.i1041sk1.2026` p. 4; `irs.dft.i1065sk1.2026` p. 29; `irs.dft.i1120ssk.2026` p. 17; `irs.i8960.2025` pp. 8, 13 |
| `us.k1.{i}.is_ptp` | Bool | Publicly Traded Partnership (`Unsupported`) | `irs.dft.i1065sk1.2026` pp. 9–11, 14 |
| `us.k1.{i}.has_foreign_k2_k3_or_ftc` | Bool | Foreign partnership / Schedules K-2/K-3 / foreign taxes (`Unsupported`) | `irs.dft.i1065sk1.2026` p. 24; `irs.dft.i1120ssk.2026` p. 15 |
| `us.k1.{i}.sec_179_deduction` | Money | `1065` Box 12 / `1120-S` Box 11 § 179 deduction (`Unsupported` if `!= 0`) | `irs.dft.f1040se.2026` p. 2; `irs.dft.i1065sk1.2026` p. 18; `irs.dft.i1120ssk.2026` p. 10 |
| `us.k1.{i}.sec_1231_gain_loss` | Money | `1065` Box 10 / `1120-S` Box 9 § 1231 gain/loss (`Unsupported` if `!= 0`) | `irs.dft.i1065sk1.2026` p. 16; `irs.dft.i1120ssk.2026` p. 8 |
| `us.k1.{i}.collectibles_or_1250` | Money | `1065` Boxes 9b/9c / `1120-S` Boxes 8b/8c / `1041` Boxes 4b/4c collectibles (28%) or unrecaptured § 1250 gain (`Unsupported` if `!= 0`) | `irs.dft.i1065sk1.2026` p. 16; `irs.dft.i1120ssk.2026` pp. 7–8; `irs.dft.i1041sk1.2026` p. 2 |
| `us.k1.{i}.amt_items` | Money | `1065` Box 17 / `1120-S` Box 15 / `1041` Box 12 AMT items (`Unsupported` if `!= 0`) | `irs.dft.i1065sk1.2026` p. 24; `irs.dft.i1120ssk.2026` p. 15; `irs.dft.i1041sk1.2026` p. 3 |
| `us.k1.{i}.unreimbursed_expenses` | Money | Unreimbursed partnership expenses (`Schedule E Line 27 Yes`, `Unsupported` if `!= 0`) | `irs.dft.f1040se.2026` p. 2; `irs.i1040se.2025` p. 10 |

## Rules & Derived Outputs

1. **Entity & Unsupported Boundaries (`us.k1.scope_check`):**
   - If any dollar amount on slot `i` is non-zero and `entity_type` is missing or not in `{"1065", "1120s", "1041"}`, emit `Severity::Error` (`"Schedule K-1 entity_type must be 1065, 1120s, or 1041"`).
   - If `entity_type != "1065"` and (`guaranteed_payments != $0` or `se_earnings != $0`), emit `Severity::Error` (`"Guaranteed payments and Box 14A self-employment earnings apply only to Form 1065 partnerships"`).
   - If `guaranteed_payments < $0`, or if `entity_type in {"1065", "1120s"}` and `royalties < $0`, or if any of `interest`, `tax_exempt_interest`, `ordinary_dividends`, `qualified_dividends` is `< $0`, or if `qualified_dividends > ordinary_dividends`, emit `Severity::Error`.
   - Emit `Severity::Unsupported` if any of `is_ptp`, `has_foreign_k2_k3_or_ftc`, `sec_179_deduction != 0`, `sec_1231_gain_loss != 0`, `collectibles_or_1250 != 0`, `amt_items != 0`, `unreimbursed_expenses != 0`, or `niit_adjustment != 0`.
   - If `entity_type in {"1065", "1120s"}` and slot `i` reports any loss (`ordinary_income < 0`, `net_rental_real_estate < 0`, `other_rental_income < 0`, `se_earnings < 0`, `st_cap_gain < 0`, or `lt_cap_gain < 0`) and `basis_at_risk_confirmed != true`, emit `Severity::Unsupported` (`"Partnership / S corporation Schedule K-1 loss requires confirmed basis (§§ 704(d)/1366(d)) and at-risk (§ 465) amount"`). (`1041` beneficiary losses are not subject to §§ 704(d)/1366(d)/465.)
   - Let `total_passive_income = us.k1.part2.passive_income + us.k1.part3.passive_income` and `total_passive_loss = us.k1.part2.passive_loss + us.k1.part3.passive_loss`. If `total_passive_loss > total_passive_income`, emit `Severity::Unsupported` (`"Net Schedule K-1 passive activity loss exceeds K-1 passive income (Form 8582 K-1 allocation out of scope)"`).

2. **Schedule E Parts I–III Aggregation (`us.sche.*`):**
   - For each slot `i`, classify `ordinary_income`:
     - If `passive` (`is_passive` defaults to `!materially_participated`): positive adds to passive income (`Part II col (h)` for `1065`/`1120s`, `Part III col (d)` for `1041`); negative magnitude (`-ordinary_income`) adds to passive loss (`Part II col (g)`, `Part III col (c)`).
     - If `!passive`: positive adds to nonpassive income (`Part II col (k)`, `Part III col (f)`); negative magnitude adds to nonpassive loss (`Part II col (i)`, `Part III col (e)`).
   - `net_rental_real_estate` and `other_rental_income`: always passive (`col (h)`/`(g)` for `1065`/`1120s`, `col (d)`/`(c)` for `1041`).
   - `guaranteed_payments` (`1065` only, `>= $0`): always adds to Part II nonpassive income `col (k)`.
   - `royalties`:
     - For `1065` Box 7 and `1120s` Box 6 (`>= $0`): per `irs.dft.i1065sk1.2026` p. 15 and `irs.dft.i1120ssk.2026` p. 7, enters **Schedule E Part I Line 4** (`us.sche.l23b` / `us.sche.l24` -> `us.sche.l26`).
     - For `1041` Box 5 (`Other Portfolio and Nonbusiness Income`): positive adds to **Schedule E Part III Line 33 `col (f)`**; negative magnitude (if any) adds to `col (e)`.
   - Schedule E Part II lines:
     - `us.sche.l29a_h = us.k1.part2.passive_income`
     - `us.sche.l29a_k = us.k1.part2.nonpassive_income`
     - `us.sche.l29b_g = us.k1.part2.passive_loss` (positive magnitude)
     - `us.sche.l29b_i = us.k1.part2.nonpassive_loss` (positive magnitude)
     - `us.sche.l30 = l29a_h + l29a_k`
     - `us.sche.l31 = l29b_g + l29b_i` (since § 179 `col (j)` is unsupported)
     - `us.sche.l32 = l30 - l31`
   - Schedule E Part III lines:
     - `us.sche.l34a_d = us.k1.part3.passive_income`
     - `us.sche.l34a_f = us.k1.part3.nonpassive_income`
     - `us.sche.l34b_c = us.k1.part3.passive_loss` (positive magnitude)
     - `us.sche.l34b_e = us.k1.part3.nonpassive_loss` (positive magnitude)
     - `us.sche.l35 = l34a_d + l34a_f`
     - `us.sche.l36 = l34b_c + l34b_e`
     - `us.sche.l37 = l35 - l36`
   - Schedule E Summary: `us.sche.l41 = us.sche.l26 + us.sche.l32 + us.sche.l37` (`-> us.sch1.l5 -> us.f461.l5` and `us.sch1.l10 -> us.f1040.l8`).

3. **Portfolio, Capital Gains, Schedule SE, QBI & NIIT:**
   - **Interest & Dividends:** `us.k1.total_interest` adds to `us.schb.l2` (`-> us.schb.l4 -> us.f1040.l2b`); `us.k1.total_tax_exempt_interest` adds to `us.f1040.l2a`; `us.k1.total_ordinary_dividends` adds to `us.schb.l5` (`-> us.schb.l6 -> us.f1040.l3b`); `us.k1.total_qualified_dividends` adds to `us.f1040.l3a`.
   - **Capital Gains (`Schedule D`):** `us.k1.total_st_cap_gain` feeds `us.schd.l5` (`-> us.schd.l7`), and `us.k1.total_lt_cap_gain` feeds `us.schd.l12` (`-> us.schd.l15`), triggering `us.capital.schedule_required = true` when non-zero.
   - **Self-Employment (`Schedule SE`):** `us.k1.se_earnings.{taxpayer,spouse}` (`1065` Box 14A only) adds to `us.schc.{person}.net_profit` before clamping nonnegative, multiplying by `0.9235`, and checking the `$400` threshold on `us.schse.{person}.l4a` (`irs.dft.i1065sk1.2026` p. 21).
   - **QBI (`Forms 8995 & 8995-A`):** Each slot's `qbi_income`, `qbi_w2_wages`, `qbi_ubia`, `qbi_is_sstb`, and active status (`!passive`, i.e., `materially_participated` without passive override) enters Form 8995 / 8995-A QBI business slots alongside Schedule C businesses (including TY2026 `$400` active QBI minimum when combined post-Schedule A/C active QBI >= `$1,000`), and `us.k1.total_reit_dividends` adds into `us.f8995.l6` and `us.f8995a.l28`.
   - **NIIT (`Form 8960`):**
     - Interest, ordinary dividends, and capital gains flow through `Form 1040` Lines 2b, 3b, 7a (`us.f8960.l12`) and are **not** re-added here.
     - `us.k1.nii = max(0, total_passive_income - total_passive_loss) + sum(royalties for all slots)` adds into `us.f8960.l12`: net passive Schedule E K-1 income (Part II + Part III) is § 1411(c)(2)(A) passive NII, and portfolio royalties (`1065` Box 7 / `1120-S` Box 6 / `1041` Box 5) are § 1411(c)(1)(A)(i) investment income (not derived in a nonpassive § 162 trade or business).
     - **NIIT Boundaries (`irs.i8960.2025` pp. 8, 13):**
       - `Form 1041 Box 14 Code H` (`irs.dft.i1041sk1.2026` p. 4) reports fiduciary § 1411 NII adjustments (for Form 8960 Line 7 — *never* Line 4b per `i8960` p. 8 — plus potential Line 13 MAGI adjustments per `i8960` p. 13); e.g., non-NII IRD in `1041` Box 5 or nonpassive Part III adjustments are carried by Box 14H.
       - `Form 1065 Box 20 Code Y` (`i1065sk1` p. 29; note Box 20U is § 743(b) basis adjustment) and `Form 1120-S Box 17 Code U` (`i1120ssk` p. 17) report supplemental § 1411 NII adjustments (primarily CFC/PFIC QEF § 1.1411-10(g) items).
       - Because Form 8960 Line 13 MAGI adjustments are outside `f8960.rs` scope, any non-zero `niit_adjustment` (`1041` Box 14H / `1065` Box 20Y / `1120-S` Box 17U) emits `Unsupported`. Also out of scope: § 1411(c)(2)(B) financial trading businesses, § 1411(c)(4) K-1 interest dispositions, and `1065` Box 4b capital guaranteed payments from a passive partnership (`Box 4c` does not separate 4a vs 4b).

## Worked Examples (TY2026 Parameters)

1. **Form 1065 Partnership (Active Partner, MFJ, AGI below QBI threshold):**
   - Inputs: MFJ, W-2 `$0`, Partnership K-1 (`1065`, `materially_participated = true`, `basis_at_risk_confirmed = true`): `ordinary_income = $80,000` (`Box 1`), `guaranteed_payments = $20,000` (`Box 4c`), `se_earnings = $100,000` (`Box 14A`), `qbi_income = $80,000` (`Box 20Z`, `guaranteed_payments` excluded from QBI per § 199A(c)(4)(B)), `interest = $1,000` (`Box 5`).
   - Schedule E Part II: `l29a_k = $100,000` -> `l30 = $100,000` -> `l32 = $100,000` -> `l41 = $100,000`.
   - Schedule SE (`taxpayer`): `l4a = round_dollars($100,000 * 0.9235) = $92,350`; `l10 = round_dollars($92,350 * 0.124) = round_dollars($11,451.40) = $11,451`; `l11 = round_dollars($92,350 * 0.029) = round_dollars($2,678.15) = $2,678`; `l12 = $14,129`; `1/2 SE ded = round_dollars($14,129 * 0.50) = round_dollars($7,064.50) = $7,065` (`Schedule SE Line 13` -> `Schedule 1 Line 15`).
   - AGI (`us.f1040.l11b`): `$100,000 (Sch E) + $1,000 (int) - $7,065 = $93,935`.
   - Standard deduction (`MFJ`): `$32,200` -> Taxable income before QBI (`us.f8995.l11`): `$61,735` (`<= $403,500` MFJ threshold).
   - QBI deduction (`us.f8995.l15`): `min(round_dollars($80,000 * 0.20) = $16,000, round_dollars($61,735 * 0.20) = $12,347) = $12,347` (same `$12,347` even if `qbi_income` is reduced by allocable SE deduction `$5,652` -> `$74,348 * 0.20 = $14,870 > $12,347`; exceeds `$400` § 199A(i) active minimum). Final Taxable Income (`us.f1040.l15`): `$49,388`.

2. **Form 1120-S S Corporation (Passive + Form 8960 NIIT + Form 8995-A W-2 Wage Phase-In):**
   - Inputs: Single, W-2 `$210,000` (`$0` withholding), K-1 slot 0 (`1120s`, `materially_participated = false`): `ordinary_income = $30,000` (`Box 1`), `lt_cap_gain = $10,000` (`Box 8a`), `qbi_income = $30,000` (`Box 17V`, `qbi_w2_wages = $10,000`, `qbi_ubia = $0`, `qbi_is_sstb = false`); K-1 slot 1 (`1120s`, `materially_participated = false`, `basis_at_risk_confirmed = true`): `net_rental_real_estate = -$12,000` (`Box 2`, `qbi_income = $0` non-trade-or-business rental).
   - Schedule E Part II: `l29a_h = $30,000`, `l29b_g = $12,000`, `l30 = $30,000`, `l31 = $12,000`, `l32 = $18,000` -> `l41 = $18,000` (allowed since `$12,000 <= $30,000`).
   - Schedule D / Form 1040 Line 7a: `$10,000`. Total income / AGI (`us.f1040.l11b`): `$210,000 + $18,000 + $10,000 = $238,000`.
   - Form 8960 NIIT: `l12 (nii) = $10,000 (L7a) + $18,000 (passive K-1 net) = $28,000`; `magi_excess = $238,000 - $200,000 = $38,000`; `l17 = round_dollars(min($28,000, $38,000) * 0.038) = $1,064`.
   - Form 8995-A QBI (`$221,900` TI pre-QBI > `$201,750` Single threshold, `< $276,750` ceiling):
     - Standard deduction (`Single`): `$16,100` -> `us.f8995.l11` (`f8995a.l20 / l33`) = `$238,000 - $16,100 = $221,900`.
     - `phasein_pct` (`l24`) = `round_4(($221,900 - $201,750) / $75,000)` = `round_4(0.268666...)` = `0.2687`.
     - Business 0 (`l2 = $30,000`, `l4 = $10,000`, `l7 = $0`): `l3 = $6,000`; `l5 = $5,000` (`50% * $10,000`); `l6 = $2,500`; `l8 = $0`; `l9 = $2,500`; `l10 = max($5,000, $2,500) = $5,000`; `l11 = min($6,000, $5,000) = $5,000`.
     - Part III (`l10 < l3` in phase-in): `l19 = $6,000 - $5,000 = $1,000`; `l25 = round_dollars($1,000 * 0.2687) = round_dollars($268.70) = $269`; `l26` (`l12`) = `$6,000 - $269 = $5,731` -> `l13 = l15 = l16 = l32 = $5,731`.
     - Part IV income limit: `l34 = $10,000` (`lt_cap_gain`), `l35 = $221,900 - $10,000 = $211,900`, `l36 = $42,380` -> `l37 = $5,731`; `l40 = $0` (passive) -> `us.f8995a.l41` (`us.f8995.l15`) = **`$5,731`**. Final Taxable Income (`us.f1040.l15`): `$216,169`.

3. **Form 1041 Trust Beneficiary (Part III + Interest/Dividends/QBI):**
   - Inputs: Single, `1041` beneficiary K-1: `interest = $2,500` (`Box 1`), `ordinary_dividends = $4,000` (`Box 2a`), `qualified_dividends = $3,000` (`Box 2b`), `royalties = $5,000` (`Box 5`, Other Portfolio/Nonbusiness Income), `ordinary_income = $6,000` (`Box 6`, `materially_participated = false`), `reit_dividends = $1,500` (`Box 14I`).
   - Interest `$2,500` (`us.schb.l2` -> `1040 L2b`; Schedule B required since `> $1,500`), dividends `$4,000` (`1040 L3b`) / `$3,000` (`1040 L3a`).
   - Schedule E Part III: `l34a_d = $6,000`, `l34a_f = $5,000`, `l35 = $11,000`, `l36 = $0`, `l37 = $11,000` -> `l41 = $11,000`.
   - AGI (`us.f1040.l11b`): `$2,500 + $4,000 + $11,000 = $17,500`. Standard deduction (`Single`): `$16,100` -> `us.f8995.l11` = `$1,400`.
   - REIT QBI (`us.f8995.l6 -> l9`): `round_dollars($1,500 * 0.20) = $300`, `f8995.l10 = $300`; however `f8995.l12 = $3,000` (`qualified_dividends`), so `f8995.l13 = max(0, $1,400 - $3,000) = $0`, `f8995.l14 = $0` -> `us.f8995.l15 = min($300, $0) = $0` (and `active_qbi = $0`, so no `$400` § 199A(i) minimum).
   - NIIT (`us.k1.nii = $6,000 + $5,000 = $11,000`): AGI `$17,500 < $200,000` Single threshold -> `$0` NIIT.

## Verification log

- **Audit date:** 2026-12-02 (independent second-person review against cached official IRS PDFs in `research/cache/`, `research/sources/us-2026-params.toml`, `research/sources/us-2026-k1-params.toml`, and `crates/t4a-fed-2026/src/rules/{f8995.rs,f8995a.rs,f8960.rs,sche.rs,schse.rs,capital.rs}`).
- **PDFs & citations verified:**
  - `irs.dft.f1040se.2026.pdf` (pp. 1–3, PDF pp. 2–4): verified Part II Lines 27–32 (`28(a)-(k)`, `29a(h),(k)`, `29b(g),(i),(j)`, `30`, `31`, `32`), Part III Lines 33–37 (`33(a)-(f)`, `34a(d),(f)`, `34b(c),(e)`, `35`, `36`, `37`), Part V Line 41. Fixed header typo `us.sche.l29a_g` -> `us.sche.l29a_h` (line 29a has no column `(g)`).
  - `irs.dft.i1065sk1.2026.pdf`: verified Boxes 1, 2, 3 (printed p. 14 / PDF p. 15), Boxes 4a–4c, 5, 6a, 6b, 7, 8, 9a (printed p. 15 / PDF p. 16), Box 10 (p. 16), Box 12 (p. 18), Box 14A (pp. 21–22), Box 16/17/18A (p. 24), Box 20U (§ 743(b)) vs Box 20Y (NII) & Box 20Z (§ 199A) (pp. 29–30, 35). Standardized mixed PDF/printed page citations to printed pages.
  - `irs.dft.i1120ssk.2026.pdf`: verified Boxes 1, 2 (printed pp. 6–7 / PDF pp. 7–8), Boxes 3, 4, 5a, 5b, 6, 7, 8a (printed p. 7 / PDF p. 8), Box 9 (p. 8), Box 11 (p. 10), Box 15/16A (p. 15), Box 17U (NII) & Box 17V (§ 199A) (pp. 17–18). Standardized page citations to printed pages.
  - `irs.dft.i1041sk1.2026.pdf`: verified Boxes 1, 2a, 2b, 3, 4a, 5, 6–8 (printed p. 2 / PDF p. 3), Box 12 (p. 3), Box 14H (NIIT -> Form 8960 Line 7) & Box 14I (§ 199A) (p. 4). Noted that `i1041sk1` beneficiary instructions start Box 14 at Code C (while Box 14A tax-exempt interest is on Schedule K-1 Form 1041 p. 2 summary / Form 1041 instructions).
  - `irs.dft.f8995a.2026.pdf` & `irs.dft.i8995a.2026.pdf`: verified 2026 thresholds (`$201,750` Single/HOH/QSS, `$201,775` MFS, `$403,500` MFJ), phase-in ranges (`$75,000` / `$150,000` MFJ), guaranteed payment QBI exclusion (`p. 3`, `p. 10` Flow Chart #11), SE deduction QBI note (`p. 3`), and § 199A(i) `$400` active QBI minimum on Line 40 (`p. 7`, passive income excluded).
  - `irs.i8960.2025.pdf`: verified Line 4a/4b vs Line 7 interaction (`pp. 8, 13`) — Part III trust/estate exclusions go on Line 7 (from `1041` Box 14H), never Line 4b, and positive/trust-indicated Box 14H also adjusts Line 13 MAGI.
- **Substantive fixes applied:**
  1. Separated `1065` Box 7 / `1120-S` Box 6 royalties (Schedule E Part I Line 4, `us.sche.l23b..l26`) from `1041` Box 5 (`Schedule E Part III Line 33 col (f)`), and included portfolio royalties in `us.k1.nii` under § 1411(c)(1)(A)(i).
  2. Added `us.k1.{i}.niit_adjustment` (`1041` Box 14H / `1065` Box 20Y / `1120-S` Box 17U -> `Unsupported` if `!= 0`) and documented the `1065` Box 20U vs 20Y / Box 4b boundaries.
  3. Extended `basis_at_risk_confirmed` check to all allowed `1065`/`1120s` losses (since §§ 704(d)/1366(d)/465 apply before § 469) and added negative-input `Error` guards for guaranteed payments, `1065`/`1120-S` royalties, interest, and dividends.
  4. Completed Worked Example 2's missing Form 8995-A W-2 wage phase-in computation (`$221,900 > $201,750`) and Worked Example 3's ordinary-taxable-income QBI cap (`$1,400 - $3,000 -> $0`).
- **Python `decimal.Decimal(..., ROUND_HALF_UP)` verification run (exact output):**
  - Example 1 (`1065`, MFJ): `l4a = $92,350` (`$100,000 * 0.9235`), `l10 = $11,451` (raw `$11,451.40`), `l11 = $2,678` (raw `$2,678.15`), `l12 = $14,129`, `half_se = $7,065` (raw `$7,064.50`), `AGI = $93,935`, `TI_pre_QBI = $61,735` (`$93,935 - $32,200`), `QBI_ded = min($16,000, $12,347) = $12,347`, `TI_final = $49,388`.
  - Example 2 (`1120-S`, Single): `l32 = $18,000`, `AGI = $238,000`, `NII = $28,000`, `magi_excess = $38,000`, `NIIT = $1,064`, `TI_pre_QBI = $221,900` (`$238,000 - $16,100`), `phasein_pct = 0.2687` (raw `0.268666...`), `f8995a.l3 = $6,000`, `l5 = l10 = $5,000`, `l11 = $5,000`, `l19 = $1,000`, `l25 = $269` (raw `$268.70`), `l26 = l13 = $5,731`, `l35 = $211,900`, `l36 = $42,380`, `f8995a.l41 = $5,731`, `TI_final = $216,169`.
  - Example 3 (`1041`, Single): `l37 = $11,000`, `AGI = $17,500`, `TI_pre_QBI = $1,400`, `ord_ti = $0` (`max(0, $1,400 - $3,000)`), `reit_comp = $300`, `ti_cap = $0`, `qbi_ded = $0`.
