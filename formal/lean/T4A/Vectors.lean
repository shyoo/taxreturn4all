import T4A

open T4A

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

private def fed2025SingleBrackets : List Bracket := [
  { over := 0,        rateNum := 10, rateDen := 100 },
  { over := 1192500,  rateNum := 12, rateDen := 100 },
  { over := 4847500,  rateNum := 22, rateDen := 100 },
  { over := 10335000, rateNum := 24, rateDen := 100 },
  { over := 19730000, rateNum := 32, rateDen := 100 },
  { over := 25052500, rateNum := 35, rateDen := 100 },
  { over := 62635000, rateNum := 37, rateDen := 100 }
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

def renderVectorsJson : String :=
  let divRound := jsonArray (divRoundInputs.map fun (n, d) => formatDivRoundCase n d)
  let roundD := jsonArray (roundDollarsInputs.map formatRoundDollarsCase)
  let brackets := jsonArray (bracketInputs.map fun (name, bs, t) => formatBracketCase name bs t)
  let fifo := jsonArray (fifoInputs.map fun (bs, cap) => formatFifoCase bs cap)
  "{\n" ++
  s!"  \"div_round_half_away\": {divRound},\n" ++
  s!"  \"round_dollars\": {roundD},\n" ++
  s!"  \"eval_brackets\": {brackets},\n" ++
  s!"  \"apply_fifo\": {fifo}\n" ++
  "}"

end T4A.Vectors

def main : IO Unit :=
  IO.println T4A.Vectors.renderVectorsJson
