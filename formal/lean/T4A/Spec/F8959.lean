import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

private theorem roundDollars_zero : roundDollars 0 = 0 := by
  unfold roundDollars
  rw [divRoundHalfAway_zero 100 (by omega)]
  omega

/-- Form 8959 Parts I and II (`irs.f8959.2025` Lines 1–13 & 18; `irs.p505.2026` p. 34;
    `congress.usc26.2026 §§ 3101(b)(2), 1401(b)(2)`): Additional Medicare Tax of 0.9% on
    Medicare wages plus net self-employment earnings exceeding the filing-status threshold
    ($200,000 Single/HOH/QSS, $250,000 MFJ, $125,000 MFS), rounded to whole dollars. -/
def f8959Part12Tax (wages se threshold : Int) : Int :=
  let wExcess := max 0 (wages - threshold)
  let remThr := max 0 (threshold - wages)
  let seExcess := max 0 (se - remThr)
  roundDollars (divRoundHalfAway ((wExcess + seExcess) * 9) 1000)

/-- Accumulates `(totalBox5, totalBox6)` across Form W-2 records, summing ONLY rows with
    `box5 > 0` (`irs.f8959.2025` Part V Lines 19–20; `irs.i8959.2025` p. 4). Blank or zero
    Box 5 entries are excluded so stray Box 6 amounts do not create phantom credits. -/
def validW2Sums : List (Int × Int) → Int × Int
  | [] => (0, 0)
  | (box5, box6) :: rest =>
    let (s5, s6) := validW2Sums rest
    if 0 < box5 then (box5 + s5, box6 + s6) else (s5, s6)

/-- Form 8959 Part V Additional Medicare Tax withholding (`irs.f8959.2025` Lines 19–24;
    `irs.i8959.2025` p. 4; `irs.p505.2026` p. 34):
    sums Box 5 and Box 6 only for W-2s with `box5 > 0`, computes regular 1.45% Medicare tax
    rounded to whole dollars, and returns `max 0 (roundDollars totalBox6 - regular)`. -/
def f8959Part5Withholding (w2s : List (Int × Int)) : Int :=
  let (totalBox5, totalBox6) := validW2Sums w2s
  let regular := roundDollars (divRoundHalfAway (totalBox5 * 145) 10000)
  max 0 (roundDollars totalBox6 - regular)

private theorem validW2Sums_append_blank (w2s : List (Int × Int)) (box5 box6 : Int)
    (hle : box5 ≤ 0) :
    validW2Sums (w2s ++ [(box5, box6)]) = validW2Sums w2s := by
  induction w2s with
  | nil =>
    simp [validW2Sums]
    omega
  | cons hd tl ih =>
    rcases hd with ⟨b5, b6⟩
    simp only [List.cons_append, validW2Sums, ih]

/-- An ordinary single W-2 whose Box 6 equals the whole-dollar-rounded 1.45% regular Medicare
    tax produces zero Additional Medicare Tax withholding credit (`irs.i8959.2025` p. 4). -/
theorem f8959Part5_ordinary_w2_zero (box5 : Int) (hpos : 0 < box5) :
    f8959Part5Withholding [(box5, roundDollars (divRoundHalfAway (box5 * 145) 10000))] = 0 := by
  simp only [f8959Part5Withholding, validW2Sums, hpos, ↓reduceIte, Int.add_zero]
  rw [roundDollars_idem]
  omega

/-- A W-2 with blank/non-positive Box 5 is ignored whether prepended or appended. -/
theorem f8959Part5_blank_box5_ignored (box5 box6 : Int) (w2s : List (Int × Int))
    (hle : box5 ≤ 0) :
    f8959Part5Withholding ((box5, box6) :: w2s) = f8959Part5Withholding w2s ∧
    f8959Part5Withholding (w2s ++ [(box5, box6)]) = f8959Part5Withholding w2s := by
  constructor
  · unfold f8959Part5Withholding
    simp only [validW2Sums]
    have hnot : ¬ (0 < box5) := by omega
    simp only [hnot, ↓reduceIte]
  · unfold f8959Part5Withholding
    rw [validW2Sums_append_blank w2s box5 box6 hle]

/-- Form 8959 Part V withholding credit is always non-negative. -/
theorem f8959Part5_nonneg (w2s : List (Int × Int)) :
    0 ≤ f8959Part5Withholding w2s := by
  unfold f8959Part5Withholding
  cases validW2Sums w2s
  dsimp only
  omega

/-- Form 8959 Parts I & II Additional Medicare Tax is always non-negative. -/
theorem f8959Part12_nonneg (wages se threshold : Int) :
    0 ≤ f8959Part12Tax wages se threshold := by
  unfold f8959Part12Tax
  apply roundDollars_nonneg
  apply divRoundHalfAway_nonneg _ (by omega : 0 < (1000 : Int))
  omega

/-- When Medicare wages and combined wages + SE net earnings do not exceed the filing-status
    threshold, Form 8959 Parts I & II Additional Medicare Tax is zero. -/
theorem f8959Part12_zero_below_threshold (wages se threshold : Int)
    (hw : wages ≤ threshold) (htot : wages + se ≤ threshold) :
    f8959Part12Tax wages se threshold = 0 := by
  unfold f8959Part12Tax
  have hw_ex : max 0 (wages - threshold) = 0 := by omega
  have hrem : max 0 (threshold - wages) = threshold - wages := by omega
  have hse_ex : max 0 (se - (threshold - wages)) = 0 := by omega
  simp only [hw_ex, hrem, hse_ex, Int.add_zero, Int.zero_mul]
  rw [divRoundHalfAway_zero 1000 (by omega), roundDollars_zero]

end T4A.Spec
