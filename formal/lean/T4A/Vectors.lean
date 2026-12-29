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
  s!"  \"ostc\": {ostc}\n" ++
  "}"

end T4A.Vectors

def main : IO Unit :=
  IO.println T4A.Vectors.renderVectorsJson
