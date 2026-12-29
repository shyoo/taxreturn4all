import T4A

open T4A
open T4A.Spec

namespace T4A.Vectors

private def jsonArray (items : List String) : String :=
  "[" ++ String.intercalate ", " items ++ "]"

private def intArray (xs : List Int) : String :=
  jsonArray (xs.map toString)

private def formatDivRoundCase (n d : Int) : String :=
  s!"\{\"n\": {n}, \"d\": {d}, \"result\": {divRoundHalfAway n d}}"

private def formatRoundDollarsCase (cents : Int) : String :=
  s!"\{\"cents\": {cents}, \"result\": {roundDollars cents}}"

private def formatBracket (b : Bracket) : String :=
  s!"\{\"over\": {b.over}, \"rate_num\": {b.rateNum}, \"rate_den\": {b.rateDen}}"

private def formatBracketCase (name : String) (bs : List Bracket) (taxable : Int) : String :=
  let bsJson := jsonArray (bs.map formatBracket)
  s!"\{\"table\": \"{name}\", \"brackets\": {bsJson}, \"taxable\": {taxable}, \"tax\": {evalBrackets taxable bs}}"

private def formatFifoCase (buckets : List Int) (cap : Int) : String :=
  let (used, remaining) := applyFifo buckets cap
  s!"\{\"buckets\": {intArray buckets}, \"cap\": {cap}, \"used\": {intArray used}, \"remaining\": {intArray remaining}}"

private def formatF8959Part5Case (box5 box6 : Int) : String :=
  s!"\{\"box5\": {box5}, \"box6\": {box6}, \"withholding\": {f8959Part5Withholding [(box5, box6)]}}"

private def formatW2Pair (p : Int × Int) : String :=
  s!"\{\"box5\": {p.1}, \"box6\": {p.2}}"

private def formatF8959Part5MultiCase (w2s : List (Int × Int)) : String :=
  let w2sJson := jsonArray (w2s.map formatW2Pair)
  s!"\{\"w2s\": {w2sJson}, \"withholding\": {f8959Part5Withholding w2s}}"

private def fed2025SingleBrackets : List Bracket := [
  { over := 0,        rateNum := 10, rateDen := 100 },
  { over := 1192500,  rateNum := 12, rateDen := 100 },
  { over := 4847500,  rateNum := 22, rateDen := 100 },
  { over := 10335000, rateNum := 24, rateDen := 100 },
  { over := 19730000, rateNum := 32, rateDen := 100 },
  { over := 25052500, rateNum := 35, rateDen := 100 },
  { over := 62635000, rateNum := 37, rateDen := 100 }
]

-- TY2026 rate schedules from crates/t4a-fed-2026/params.toml (irs.rp-25-32.2025 § 4.01)
private def fed2026SingleBrackets : List Bracket := [
  { over := 0,        rateNum := 10, rateDen := 100 },
  { over := 1240000,  rateNum := 12, rateDen := 100 },
  { over := 5040000,  rateNum := 22, rateDen := 100 },
  { over := 10570000, rateNum := 24, rateDen := 100 },
  { over := 20177500, rateNum := 32, rateDen := 100 },
  { over := 25622500, rateNum := 35, rateDen := 100 },
  { over := 64060000, rateNum := 37, rateDen := 100 }
]

private def fed2026MfjBrackets : List Bracket := [
  { over := 0,        rateNum := 10, rateDen := 100 },
  { over := 2480000,  rateNum := 12, rateDen := 100 },
  { over := 10080000, rateNum := 22, rateDen := 100 },
  { over := 21140000, rateNum := 24, rateDen := 100 },
  { over := 40355000, rateNum := 32, rateDen := 100 },
  { over := 51245000, rateNum := 35, rateDen := 100 },
  { over := 76870000, rateNum := 37, rateDen := 100 }
]

private def roundingHalfTestBrackets : List Bracket := [
  { over := 0,   rateNum := 1, rateDen := 2 },
  { over := 100, rateNum := 3, rateDen := 4 }
]

private def divRoundInputs : List (Int × Int) := [
  (0, 100),
  (49, 100),
  (50, 100),
  (51, 100),
  (-49, 100),
  (-50, 100),
  (-51, 100),
  (250, 100),
  (-250, 100),
  (250, -100),
  (-250, -100),
  (3, 2),
  (-3, 2),
  (1, 2),
  (-1, 2),
  (1412955, 1000)
]

private def roundDollarsInputs : List Int := [
  0, 1, 49, 50, 51, 99, 100, 149, 150, 249, 250, 299,
  -1, -49, -50, -51, -99, -100, -149, -150, -249, -250, -299,
  123450, -123450
]

private def bracketInputs : List (String × List Bracket × Int) := [
  ("empty", [], 50000),
  ("rounding_half", roundingHalfTestBrackets, 0),
  ("rounding_half", roundingHalfTestBrackets, 1),
  ("rounding_half", roundingHalfTestBrackets, 3),
  ("rounding_half", roundingHalfTestBrackets, 100),
  ("rounding_half", roundingHalfTestBrackets, 102),
  ("rounding_half", roundingHalfTestBrackets, 103),
  ("fed_2025_single", fed2025SingleBrackets, -100),
  ("fed_2025_single", fed2025SingleBrackets, 0),
  ("fed_2025_single", fed2025SingleBrackets, 5),
  ("fed_2025_single", fed2025SingleBrackets, 1192500),
  ("fed_2025_single", fed2025SingleBrackets, 1192505),
  ("fed_2025_single", fed2025SingleBrackets, 4847500),
  ("fed_2025_single", fed2025SingleBrackets, 10000000),
  ("fed_2025_single", fed2025SingleBrackets, 10335000),
  ("fed_2025_single", fed2025SingleBrackets, 19730000),
  ("fed_2025_single", fed2025SingleBrackets, 25052500),
  ("fed_2025_single", fed2025SingleBrackets, 62635000),
  ("fed_2025_single", fed2025SingleBrackets, 100000000)
]

private def fifoInputs : List (List Int × Int) := [
  ([], 0),
  ([], 1000),
  ([400000, 600000, 500000], 0),
  ([400000, 600000, 500000], 250000),
  ([400000, 600000, 500000], 400000),
  ([400000, 600000, 500000], 750000),
  ([400000, 600000, 500000], 1500000),
  ([400000, 600000, 500000], 2000000),
  ([0, 300000, 0, 200000], 350000)
]

-- Single-W-2 valid/tie/blank-Box-5 cases matching Form 8959 Part V (irs.i8959.2025 p. 4)
private def f8959Part5Inputs : List (Int × Int) := [
  (3500000, 50800),
  (0, 3300),
  (30000000, 525000),
  (19900000, 288600),
  (25000000, 407500),
  (10000000, 140000)
]

-- Multi-W-2 Form 8959 Part V cases verifying blank Box 5 exclusion regardless of order (irs.i8959.2025 p. 4)
private def f8959Part5MultiInputs : List (List (Int × Int)) := [
  [(3500000, 50800), (0, 3300)],
  [(0, 3300), (3500000, 50800)],
  [(0, 3300), (0, 4500)],
  [(15000000, 217500), (25000000, 407500)],
  [(15000000, 217500), (0, 50000), (25000000, 407500)]
]

private def formatQdcgtCase (status : String) (taxable qualDiv netCapGain : Int) : String :=
  let (bs, zc, fc) :=
    if status == "mfj" then (fed2026MfjBrackets, (9890000 : Int), (61370000 : Int))
    else (fed2026SingleBrackets, (4945000 : Int), (54550000 : Int))
  let r := qdcgtWorksheet (fun x => roundDollars (evalBrackets x bs)) zc fc taxable qualDiv netCapGain
  s!"\{\"status\": \"{status}\", \"taxable\": {taxable}, \"qual_div\": {qualDiv}, \"net_cap_gain\": {netCapGain}, \"l9\": {r.l9}, \"l17\": {r.l17}, \"l20\": {r.l20}, \"l25\": {r.l25}}"

private def qdcgtInputs : List (String × Int × Int × Int) := [
  ("single", 4000000,  500000,  1000000),
  ("single", 12000000, 1000000, 4000000),
  ("single", 65000000, 2000000, 15000000),
  ("single", 8000000,  0,       0),
  ("mfj",    9000000,  1000000, 2000000),
  ("mfj",    25000000, 2000000, 8000000),
  ("mfj",    75000000, 3000000, 20000000),
  ("mfj",    15000000, 0,       0)
]

private def formatSsCase (status : String) (mfsTogether : Bool)
    (ss otherIncome taxExempt adjustments : Int) : String :=
  let (base, adjBase) :=
    if mfsTogether then ((0 : Int), (0 : Int))
    else if status == "mfj" then ((3200000 : Int), (4400000 : Int))
    else ((2500000 : Int), (3400000 : Int))
  let t := ssBenefitsTaxable ss otherIncome taxExempt adjustments base adjBase mfsTogether
  let mtStr := if mfsTogether then "true" else "false"
  s!"\{\"status\": \"{status}\", \"mfs_together\": {mtStr}, \"ss\": {ss}, \"other_income\": {otherIncome}, \"tax_exempt\": {taxExempt}, \"adjustments\": {adjustments}, \"taxable\": {t}}"

private def ssInputs : List (String × Bool × Int × Int × Int × Int) := [
  ("single", false, 0,       4000000, 0,      0),
  ("single", false, 2000000, 1000000, 0,      0),
  ("single", false, 2400000, 1800000, 0,      0),
  ("single", false, 2400000, 3000000, 500000, 200000),
  ("single", false, 2400000, 10000000, 0,     0),
  ("mfj",    false, 3600000, 2000000, 0,      0),
  ("mfj",    false, 3600000, 5000000, 200000, 100000),
  ("mfs",    true,  2000000, 500000,  0,      0),
  ("mfs",    true,  2000000, 4000000, 0,      0)
]

private def formatCapitalCarryoverCase (priorTi priorL7 priorL15 priorL16 priorL21 : Int) : String :=
  let (st, lt) := capitalLossCarryover priorTi priorL7 priorL15 priorL16 priorL21
  s!"\{\"prior_ti\": {priorTi}, \"prior_l7\": {priorL7}, \"prior_l15\": {priorL15}, \"prior_l16\": {priorL16}, \"prior_l21\": {priorL21}, \"st_carryover\": {st}, \"lt_carryover\": {lt}}"

private def capitalCarryoverInputs : List (Int × Int × Int × Int × Int) := [
  (5000000,  1000000,  2000000,  3000000,  0),
  (5000000,  -800000,  0,        -800000,  -300000),
  (5000000,  0,        -1200000, -1200000, -300000),
  (5000000,  -500000,  -900000,  -1400000, -300000),
  (5000000,  -200000,  -900000,  -1100000, -300000),
  (-100000,  -600000,  -400000,  -1000000, -300000),
  (-200000,  -100000,  -150000,  -250000,  -250000)
]

-- Exact TY2026 EITC params from crates/t4a-fed-2026/params.toml (irs.rp-25-32.2025 § 4.06)
private def eitcParams2026 (status : String) (children : Int) : EitcParams :=
  let isMfj := status == "mfj"
  match children with
  | 0 => { creditRateNum := 765, creditRateDen := 10000, maxCredit := 66400,
           phaseoutStart := if isMfj then 1814000 else 1086000,
           phaseoutRateNum := 765, phaseoutRateDen := 10000 }
  | 1 => { creditRateNum := 34, creditRateDen := 100, maxCredit := 442700,
           phaseoutStart := if isMfj then 3116000 else 2389000,
           phaseoutRateNum := 1598, phaseoutRateDen := 10000 }
  | 2 => { creditRateNum := 40, creditRateDen := 100, maxCredit := 731600,
           phaseoutStart := if isMfj then 3116000 else 2389000,
           phaseoutRateNum := 2106, phaseoutRateDen := 10000 }
  | _ => { creditRateNum := 45, creditRateDen := 100, maxCredit := 823100,
           phaseoutStart := if isMfj then 3116000 else 2389000,
           phaseoutRateNum := 2106, phaseoutRateDen := 10000 }

private def formatEitcCase (status : String) (children earned agi : Int) : String :=
  let credit := statutoryEitc (eitcParams2026 status children) earned agi
  s!"\{\"status\": \"{status}\", \"children\": {children}, \"earned\": {earned}, \"agi\": {agi}, \"credit\": {credit}}"

private def eitcInputs : List (String × Int × Int × Int) := [
  ("single", 0, 0,       0),
  ("single", 0, 500000,  500000),
  ("single", 0, 950000,  950000),
  ("single", 0, 1500000, 1500000),
  ("single", 1, 800000,  800000),
  ("single", 1, 1800000, 1800000),
  ("single", 1, 3000000, 3500000),
  ("mfj",    2, 1200000, 1200000),
  ("mfj",    2, 2500000, 2500000),
  ("mfj",    2, 4500000, 4500000),
  ("single", 3, 1000000, 1000000),
  ("single", 3, 2000000, 2000000),
  ("single", 3, 4000000, 4800000)
]

private def formatOstcCase (otherQual homeBase homeTax otherPaid decimalPlaces scale : Int) : String :=
  let homeLimit := ostcHomeLimit otherQual homeBase homeTax scale
  let credit := ostcCredit otherQual homeBase homeTax otherPaid scale
  s!"\{\"other_qual\": {otherQual}, \"home_base\": {homeBase}, \"home_tax\": {homeTax}, \"other_paid\": {otherPaid}, \"decimal_places\": {decimalPlaces}, \"scale\": {scale}, \"home_limit\": {homeLimit}, \"credit\": {credit}}"

private def ostcInputs : List (Int × Int × Int × Int × Int × Int) := [
  (4000000,  10000000, 480000, 250000, 3, 1000),
  (15000000, 10000000, 480000, 600000, 3, 1000),
  (0,        10000000, 480000, 250000, 3, 1000),
  (4000000,  0,        480000, 250000, 3, 1000),
  (6000000,  10000000, 480000, 150000, 3, 1000),
  (3333300,  10000000, 500000, 300000, 6, 1000000)
]

-- Form 1040 nonrefundable credit cap & refund/owed balance scenarios (irs.f1040.2025 pp. 1–2)
private def formatF1040BalanceCase (wages withholding childCount saversContrib seProfit requestedApply : Int) : String :=
  let stdDed : Int := 1610000
  let l12se := schSeTotalTax seProfit 0 18450000
  let l13se := schSeDeduction l12se
  let agi := max 0 (wages + seProfit - l13se)
  let taxable := max 0 (agi - stdDed)
  let l18 := roundDollars (evalBrackets taxable fed2026SingleBrackets)
  let savers := f8880Credit { t50 := 2425000, t20 := 2625000, t10 := 4025000 } (min saversContrib 200000) agi l18
  let ctc := min (childCount * 220000) (max 0 (l18 - savers))
  let l21 := ctc + savers
  let l22 := f1040AfterCredits l18 l21
  let l23 := l12se
  let l24 := f1040TotalTax l18 l21 l23
  let l33 := withholding
  let l34 := f1040Overpaid l33 l24
  let l36 := f1040AppliedEst l34 0 requestedApply
  let l35a := f1040Refund l34 0 l36
  let l37 := f1040AmountOwed l24 0 l33
  s!"\{\"wages\": {wages}, \"withholding\": {withholding}, \"child_count\": {childCount}, \"savers_contrib\": {saversContrib}, \"se_profit\": {seProfit}, \"requested_apply\": {requestedApply}, \"l18\": {l18}, \"l21\": {l21}, \"l22\": {l22}, \"l23\": {l23}, \"l24\": {l24}, \"l33\": {l33}, \"l34\": {l34}, \"l35a\": {l35a}, \"l36\": {l36}, \"l37\": {l37}}"

private def f1040BalanceInputs : List (Int × Int × Int × Int × Int × Int) := [
  -- Refund + partial estimated-tax application
  (5000000, 600000, 0, 0, 0, 50000),
  -- Nonrefundable Saver's Credit capped at Line 18 ($1,000 tentative -> $790); Line 22 = 0
  (2400000, 100000, 0, 200000, 0, 0),
  -- Saver's Credit wipes out Line 18 regular tax; Line 23 SE tax remains due on Line 24
  (2400000, 100000, 0, 200000, 1000000, 0),
  -- Balance due
  (8000000, 400000, 0, 0, 0, 0),
  -- Exact break-even (taxable = $33,900 -> exact $3,820 tax)
  (5000000, 382000, 0, 0, 0, 10000)
]

-- Schedule SE TY2026 ss_wage_base = $184,500 (irs.f1040es.2026 pp. 2, 9; irs.f1040sse.2025)
private def formatSchSeCase (netProfit w2SsWages : Int) : String :=
  let l4a := schSeNetEarnings netProfit
  let l10 := schSeSsTax l4a w2SsWages 18450000
  let l11 := schSeMedicareTax l4a
  let l12 := l10 + l11
  let l13 := schSeDeduction l12
  s!"\{\"net_profit\": {netProfit}, \"w2_ss_wages\": {w2SsWages}, \"l4a\": {l4a}, \"l10\": {l10}, \"l11\": {l11}, \"l12\": {l12}, \"l13\": {l13}}"

private def schSeInputs : List (Int × Int) := [
  (40000,    0),        -- 92.35% = $369.40 -> $369 < $400 min threshold
  (43300,    0),        -- 92.35% = $399.88 -> $400 >= $400 min threshold
  (5000000,  0),        -- ordinary $50,000 profit
  (10000000, 15000000), -- partial SS cap room ($34,500 left)
  (10000000, 18450000), -- W-2 already at full $184,500 SS cap
  (25000000, 0)         -- SE earnings above $184,500 SS cap
]

-- Form 8960 NIIT 3.8% (irs.f8960.2025 Lines 12–17; irs.p505.2026 p. 34)
private def formatF8960Case (status : String) (wages nii : Int) : String :=
  let thr : Int :=
    if status == "mfj" then 25000000
    else if status == "mfs" then 12500000
    else 20000000
  let magi := wages + nii
  let niit := f8960NiitTax nii magi thr
  s!"\{\"status\": \"{status}\", \"wages\": {wages}, \"nii\": {nii}, \"magi\": {magi}, \"niit\": {niit}}"

private def f8960Inputs : List (String × Int × Int) := [
  ("single", 15000000, 4000000),  -- MAGI $190k < $200k threshold
  ("single", 18000000, 5000000),  -- MAGI excess $30k < NII $50k
  ("single", 25000000, 2000000),  -- NII $20k < MAGI excess $70k
  ("single", 22000000, 0),        -- zero NII above threshold
  ("mfj",    22000000, 6000000),  -- MAGI excess $30k < NII $60k
  ("mfs",    11000000, 4000000)   -- MAGI $150k > $125k MFS threshold
]

-- Form 1040-X TY2026 reconciliation (irs.dft.f1040x.2026 pp. 2–3; irs.i1040x.2025 pp. 7–10)
private def formatF1040xCase (origWages origWithholding amendWages amendCharity taxPaidOrig applyEst : Int) : String :=
  let stdDed : Int := 1610000
  let origTi := max 0 (origWages - stdDed)
  let origTax := roundDollars (evalBrackets origTi fed2026SingleBrackets)
  let origOverpay := f1040Overpaid origWithholding origTax
  let amendTi := max 0 (amendWages - stdDed - min amendCharity 100000)
  let totalTaxC := roundDollars (evalBrackets amendTi fed2026SingleBrackets)
  let agiB := f1040xColB origWages amendWages
  let totalPayments := origWithholding + taxPaidOrig
  let l19 := f1040xLine19 totalPayments origOverpay
  let owed := f1040xAmountOwed totalTaxC totalPayments origOverpay
  let overpayment := f1040xOverpayment totalTaxC totalPayments origOverpay
  let appliedEst := f1040xAppliedEst overpayment applyEst
  let refund := f1040xRefund overpayment appliedEst
  s!"\{\"orig_wages\": {origWages}, \"orig_withholding\": {origWithholding}, \"amend_wages\": {amendWages}, \"amend_charity\": {amendCharity}, \"tax_paid_orig\": {taxPaidOrig}, \"apply_est\": {applyEst}, \"agi_a\": {origWages}, \"agi_b\": {agiB}, \"agi_c\": {amendWages}, \"total_tax_c\": {totalTaxC}, \"l19\": {l19}, \"owed\": {owed}, \"overpayment\": {overpayment}, \"refund\": {refund}, \"applied_est\": {appliedEst}}"

private def f1040xInputs : List (Int × Int × Int × Int × Int × Int) := [
  -- Add $1,000 non-itemizer charity -> refund + partial apply to est
  (6000000, 700000, 6000000, 100000, 0, 5000),
  -- Add $10,000 wages -> amount owed
  (6000000, 700000, 7000000, 0,      0, 0),
  -- No-change break-even
  (6000000, 700000, 6000000, 0,      0, 0),
  -- Additional wages + tax paid with original covering part of increase
  (6000000, 700000, 7000000, 0,      100000, 0)
]

-- Form 8995 QBI 20% deduction (congress.usc26.2026 § 199A(a),(i); irs.dft.f8995.2026)
private def formatF8995Case (totalQbi reitPtp taxableBeforeQbi qualDiv : Int) (isActive : Bool) : String :=
  let activeQbi := if isActive then totalQbi else 0
  let l5 := f8995QbiComponent totalQbi
  let l9 := f8995ReitComponent reitPtp
  let l14 := f8995TiLimit taxableBeforeQbi qualDiv
  let l15 := f8995Deduction totalQbi reitPtp taxableBeforeQbi qualDiv activeQbi
  let actStr := if isActive then "true" else "false"
  s!"\{\"total_qbi\": {totalQbi}, \"reit_ptp\": {reitPtp}, \"taxable_before_qbi\": {taxableBeforeQbi}, \"qual_div\": {qualDiv}, \"is_active\": {actStr}, \"l5\": {l5}, \"l9\": {l9}, \"l14\": {l14}, \"l15\": {l15}}"

private def f8995Inputs : List (Int × Int × Int × Int × Bool) := [
  (5000000, 0,       8000000, 0,       false), -- QBI-limited ($10k < $16k)
  (8000000, 0,       6000000, 2000000, false), -- TI-limited after qual div ($8k < $16k)
  (3000000, 1000000, 9000000, 0,       false), -- QBI + REIT/PTP ($6k + $2k = $8k)
  (120000,  0,       5000000, 0,       true),  -- § 199A(i) active QBI >= $1,000 -> $400 min
  (0,       0,       5000000, 0,       false), -- zero QBI
  (1000000, 0,       0,       0,       false)  -- positive QBI, zero TI limit
]

-- Form 6251 AMT exemption phaseout & 26%/28% two-tier brackets (irs.rp-25-32.2025 §§ 4.10–4.11)
private def formatF6251Case (status : String) (wages isoSpread : Int) : String :=
  let (baseEx, start, bp, off) :=
    if status == "mfj" then ((14020000 : Int), (100000000 : Int), (24450000 : Int), (489000 : Int))
    else if status == "mfs" then ((7010000 : Int), (50000000 : Int), (12225000 : Int), (244500 : Int))
    else ((9010000 : Int), (50000000 : Int), (24450000 : Int), (489000 : Int))
  let amtiRaw := wages + isoSpread
  let l5 := f6251Exemption amtiRaw baseEx start
  let l6 := max 0 (amtiRaw - l5)
  let l7 := f6251AmtOrdinaryTax l6 bp off
  s!"\{\"status\": \"{status}\", \"wages\": {wages}, \"iso_spread\": {isoSpread}, \"amti_raw\": {amtiRaw}, \"l5\": {l5}, \"l6\": {l6}, \"l7\": {l7}}"

private def f6251Inputs : List (String × Int × Int) := [
  ("single", 15000000,  0),        -- below phaseout, below breakpoint
  ("single", 25000000,  8460000),  -- exact $244,500 breakpoint ($334,600 - $90,100)
  ("single", 35000000,  10000000), -- above breakpoint, below phaseout
  ("single", 60000000,  0),        -- mid 50% exemption phaseout
  ("single", 80000000,  0),        -- exemption fully phased out to $0
  ("mfj",    110000000, 0),        -- MFJ mid 50% exemption phaseout
  ("mfs",    19235000,  0),        -- MFS exact $122,250 breakpoint ($192,350 - $70,100)
  ("mfs",    55000000,  0)         -- MFS mid phaseout below $640,200 addback
]

-- Form 8889 MFJ 12-month family HSA split ($8,750 pool, irs.rp-25-19.2025 §§ 2.01–2.02)
private def formatF8889Case (customSplit : Bool) (allocTp personalTp employerTp timelyTp personalSp employerSp timelySp : Int) : String :=
  let pool : Int := 875000
  let (limitTp, limitSp) := if customSplit then f8889FamilySplit pool allocTp else f8889DefaultHalfSplit pool
  let dedTp := f8889Deduction personalTp employerTp limitTp
  let dedSp := f8889Deduction personalSp employerSp limitSp
  let excessTp := f8889Excess personalTp employerTp limitTp timelyTp
  let excessSp := f8889Excess personalSp employerSp limitSp timelySp
  let csStr := if customSplit then "true" else "false"
  s!"\{\"custom_split\": {csStr}, \"alloc_tp\": {allocTp}, \"personal_tp\": {personalTp}, \"employer_tp\": {employerTp}, \"timely_tp\": {timelyTp}, \"personal_sp\": {personalSp}, \"employer_sp\": {employerSp}, \"timely_sp\": {timelySp}, \"limit_tp\": {limitTp}, \"limit_sp\": {limitSp}, \"ded_tp\": {dedTp}, \"ded_sp\": {dedSp}, \"excess_tp\": {excessTp}, \"excess_sp\": {excessSp}}"

private def f8889Inputs : List (Bool × Int × Int × Int × Int × Int × Int × Int) := [
  -- Default 50/50 split ($4,375 / $4,375), both spouses active
  (false, 0,      300000, 100000, 0,     200000, 50000,  0),
  -- Custom agreed split ($6,000 / $2,750)
  (true,  600000, 450000, 150000, 0,     200000, 75000,  0),
  -- Custom 100/0 split ($8,750 / $0) with excess on taxpayer
  (true,  875000, 700000, 250000, 0,     0,      0,      0),
  -- Excess partially offset by timely withdrawn excess
  (true,  500000, 400000, 200000, 50000, 300000, 100000, 0)
]

-- Form 8606 pro-rata basis (scale = 1,000,000, irs.blank.f8606.2025 p. 1; irs.i8606.2025)
private def formatF8606Case (basis yearEndValue distribution conversion : Int) : String :=
  let scale : Int := 1000000
  let denom := max 0 yearEndValue + max 0 distribution + max 0 conversion
  let ratioScaled := f8606BasisRatio (max 0 basis) denom scale
  let nontaxable := f8606ProRataNontaxable basis yearEndValue distribution conversion scale
  let taxable := f8606ProRataTaxable basis yearEndValue distribution conversion scale
  s!"\{\"basis\": {basis}, \"year_end_value\": {yearEndValue}, \"distribution\": {distribution}, \"conversion\": {conversion}, \"scale\": {scale}, \"ratio_scaled\": {ratioScaled}, \"nontaxable\": {nontaxable}, \"taxable\": {taxable}}"

private def f8606Inputs : List (Int × Int × Int × Int) := [
  (0,       9000000, 1000000, 0),       -- zero basis -> fully taxable
  (1500000, 0,       1000000, 0),       -- basis > denom -> clamped ratio = 1.0
  (600000,  9000000, 1000000, 0),       -- exact 6% pro-rata ($600 nontaxable)
  (500000,  1000000, 500000,  0),       -- repeating 1/3 ratio
  (200000,  1500000, 300000,  200000)   -- distribution + Roth conversion
]

-- Form 8880 Saver's Credit (irs.n-25-67.2025 pp. 3–4; irs.f8880.2025)
private def formatF8880Case (status : String) (wages contribTp contribSp distributionsTp : Int) : String :=
  let tiers : SaversTiers :=
    if status == "mfj" then { t50 := 4850000, t20 := 5250000, t10 := 8050000 }
    else if status == "hoh" then { t50 := 3637500, t20 := 3937500, t10 := 6037500 }
    else { t50 := 2425000, t20 := 2625000, t10 := 4025000 }
  let stdDed : Int :=
    if status == "mfj" then 3220000
    else if status == "hoh" then 2415000
    else 1610000
  let bs := if status == "mfj" then fed2026MfjBrackets else fed2026SingleBrackets
  let taxLimit :=
    if status == "hoh" then 0
    else roundDollars (evalBrackets (max 0 (wages - stdDed)) bs)
  let qTp := f8880QualifyingContrib contribTp distributionsTp 200000
  let qSp := if status == "mfj" then f8880QualifyingContrib contribSp 0 200000 else 0
  let qTot := qTp + qSp
  let ratePct := f8880RatePct tiers wages
  let tentative := f8880TentativeCredit tiers qTot wages
  let credit := f8880Credit tiers qTot wages taxLimit
  s!"\{\"status\": \"{status}\", \"wages\": {wages}, \"contrib_tp\": {contribTp}, \"contrib_sp\": {contribSp}, \"distributions_tp\": {distributionsTp}, \"tax_limit\": {taxLimit}, \"rate_pct\": {ratePct}, \"tentative\": {tentative}, \"credit\": {credit}}"

private def f8880Inputs : List (String × Int × Int × Int × Int) := [
  ("single", 2000000, 300000, 0,      0),      -- 50% tier, $2k cap, tax-limited ($390 < $1,000)
  ("single", 2425000, 200000, 0,      0),      -- 50% exact upper boundary
  ("single", 2600000, 200000, 0,      50000),  -- 20% tier with $500 distribution offset
  ("single", 3500000, 200000, 0,      0),      -- 10% tier, untax-limited
  ("single", 4500000, 200000, 0,      0),      -- 0% tier above ceiling
  ("mfj",    4800000, 200000, 200000, 0),      -- MFJ 50% tier, both spouses, tax-limited
  ("mfj",    6000000, 200000, 200000, 0)       -- MFJ 10% tier, $400 credit
]

-- OBBBA Schedule A SALT cap (congress.pl119-21.2025 § 70120; irs.dft.f1040sa.2026 Line 5e)
private def formatSchaSaltCase (status : String) (magi saltPaid : Int) : String :=
  let isMfs := status == "mfs"
  let thr : Int := if isMfs then 25250000 else 50500000
  let l9 := schASaltPreMfsCap magi thr
  let cap := schASaltCap magi isMfs
  let allowed := schASaltAllowed saltPaid magi isMfs
  s!"\{\"status\": \"{status}\", \"magi\": {magi}, \"salt_paid\": {saltPaid}, \"l9\": {l9}, \"cap\": {cap}, \"allowed\": {allowed}}"

private def schaSaltInputs : List (String × Int × Int) := [
  ("single", 40000000, 5000000), -- plateau $40,400
  ("single", 55000000, 5000000), -- mid phase-down: $40,400 - $13,500 = $26,900
  ("single", 65000000, 5000000), -- floor $10,000
  ("single", 40000000, 1800000), -- salt paid < cap
  ("mfj",    50500000, 5000000), -- exact threshold $40,400
  ("mfs",    25250000, 3000000), -- MFS exact half plateau $20,200
  ("mfs",    27250000, 3000000), -- MFS mid even-dollar l9 = $34,400 -> $17,200
  ("mfs",    27750000, 3000000), -- MFS mid odd-dollar l9 = $32,900 -> $16,450
  ("mfs",    40000000, 3000000)  -- MFS floor $5,000
]

-- Schedule A Medical 7.5% AGI floor (congress.usc26.2026 § 213(a); irs.dft.f1040sa.2026 Lines 1–4)
private def formatSchaMedicalCase (agi expenses : Int) : String :=
  let floor := schAMedicalFloor agi
  let deduction := schAMedicalDeduction expenses agi
  s!"\{\"agi\": {agi}, \"expenses\": {expenses}, \"floor\": {floor}, \"deduction\": {deduction}}"

private def schaMedicalInputs : List (Int × Int) := [
  (0,        500000),  -- zero AGI
  (10000000, 500000),  -- expenses below 7.5% floor
  (10000000, 1200000), -- expenses above 7.5% floor
  (3334000,  400000)   -- half-dollar tie: $33,340 * 7.5% = $2,500.50 -> $2,501
]

-- Schedule E / Form 8582 $25,000 rental special allowance (congress.usc26.2026 § 469(i))
private def formatScheRentalCase (status : String) (mfsApart : Bool) (magi netLoss : Int) : String :=
  let (ceiling, maxAllow) :=
    if status == "mfs" && mfsApart then ((7500000 : Int), (1250000 : Int))
    else if status == "mfs" then ((0 : Int), (0 : Int))
    else ((15000000 : Int), (2500000 : Int))
  let cap := schESpecialAllowanceCap magi ceiling maxAllow
  let allowance := schESpecialAllowance netLoss magi ceiling maxAllow
  let maStr := if mfsApart then "true" else "false"
  s!"\{\"status\": \"{status}\", \"mfs_apart\": {maStr}, \"magi\": {magi}, \"net_loss\": {netLoss}, \"cap\": {cap}, \"allowance\": {allowance}}"

private def scheRentalInputs : List (String × Bool × Int × Int) := [
  ("single", false, 8000000,  3000000), -- below $100k -> $25,000 cap
  ("single", false, 12000000, 3000000), -- mid phaseout -> $15,000 cap
  ("single", false, 12000000, 1000000), -- net loss < cap
  ("single", false, 16000000, 3000000), -- above $150k ceiling -> $0
  ("mfs",    true,  6000000,  2000000), -- MFS apart mid phaseout -> $7,500 cap
  ("mfs",    false, 5000000,  2000000)  -- MFS together -> $0
]

def renderVectorsJson : String :=
  let divRound := jsonArray (divRoundInputs.map fun (n, d) => formatDivRoundCase n d)
  let roundD := jsonArray (roundDollarsInputs.map formatRoundDollarsCase)
  let brackets := jsonArray (bracketInputs.map fun (name, bs, t) => formatBracketCase name bs t)
  let fifo := jsonArray (fifoInputs.map fun (bs, cap) => formatFifoCase bs cap)
  let f8959 := jsonArray (f8959Part5Inputs.map fun (b5, b6) => formatF8959Part5Case b5 b6)
  let f8959Multi := jsonArray (f8959Part5MultiInputs.map formatF8959Part5MultiCase)
  let qdcgt := jsonArray (qdcgtInputs.map fun (st, ti, qd, cg) => formatQdcgtCase st ti qd cg)
  let ss := jsonArray (ssInputs.map fun (st, mt, s, o, te, adj) => formatSsCase st mt s o te adj)
  let capCo := jsonArray (capitalCarryoverInputs.map fun (ti, l7, l15, l16, l21) => formatCapitalCarryoverCase ti l7 l15 l16 l21)
  let eitc := jsonArray (eitcInputs.map fun (st, ch, e, a) => formatEitcCase st ch e a)
  let ostc := jsonArray (ostcInputs.map fun (oq, hb, ht, op, dp, sc) => formatOstcCase oq hb ht op dp sc)
  let f1040Bal := jsonArray (f1040BalanceInputs.map fun (w, wh, cc, sc, se, ra) => formatF1040BalanceCase w wh cc sc se ra)
  let schSe := jsonArray (schSeInputs.map fun (np, w2ss) => formatSchSeCase np w2ss)
  let f8960 := jsonArray (f8960Inputs.map fun (st, w, nii) => formatF8960Case st w nii)
  let f1040x := jsonArray (f1040xInputs.map fun (ow, owh, aw, ac, tp, ae) => formatF1040xCase ow owh aw ac tp ae)
  let f8995 := jsonArray (f8995Inputs.map fun (q, r, ti, qd, act) => formatF8995Case q r ti qd act)
  let f6251 := jsonArray (f6251Inputs.map fun (st, w, iso) => formatF6251Case st w iso)
  let f8889 := jsonArray (f8889Inputs.map fun (cs, a, ptp, etp, ttp, psp, esp, tsp) => formatF8889Case cs a ptp etp ttp psp esp tsp)
  let f8606 := jsonArray (f8606Inputs.map fun (b, ye, d, c) => formatF8606Case b ye d c)
  let f8880 := jsonArray (f8880Inputs.map fun (st, w, ctp, csp, dtp) => formatF8880Case st w ctp csp dtp)
  let schaSalt := jsonArray (schaSaltInputs.map fun (st, m, sp) => formatSchaSaltCase st m sp)
  let schaMed := jsonArray (schaMedicalInputs.map fun (a, e) => formatSchaMedicalCase a e)
  let scheRent := jsonArray (scheRentalInputs.map fun (st, ma, m, nl) => formatScheRentalCase st ma m nl)
  "{\n" ++
  s!"  \"div_round_half_away\": {divRound},\n" ++
  s!"  \"round_dollars\": {roundD},\n" ++
  s!"  \"eval_brackets\": {brackets},\n" ++
  s!"  \"apply_fifo\": {fifo},\n" ++
  s!"  \"f8959_part5\": {f8959},\n" ++
  s!"  \"f8959_part5_multi\": {f8959Multi},\n" ++
  s!"  \"qdcgt\": {qdcgt},\n" ++
  s!"  \"ss_benefits\": {ss},\n" ++
  s!"  \"capital_carryover\": {capCo},\n" ++
  s!"  \"eitc\": {eitc},\n" ++
  s!"  \"ostc\": {ostc},\n" ++
  s!"  \"f1040_balance\": {f1040Bal},\n" ++
  s!"  \"sch_se\": {schSe},\n" ++
  s!"  \"f8960_niit\": {f8960},\n" ++
  s!"  \"f1040x\": {f1040x},\n" ++
  s!"  \"f8995_qbi\": {f8995},\n" ++
  s!"  \"f6251_amt\": {f6251},\n" ++
  s!"  \"f8889_hsa\": {f8889},\n" ++
  s!"  \"f8606_pro_rata\": {f8606},\n" ++
  s!"  \"f8880_savers\": {f8880},\n" ++
  s!"  \"scha_salt\": {schaSalt},\n" ++
  s!"  \"scha_medical\": {schaMed},\n" ++
  s!"  \"sche_rental_allowance\": {scheRent}\n" ++
  "}"

end T4A.Vectors

def main : IO Unit :=
  IO.println T4A.Vectors.renderVectorsJson
