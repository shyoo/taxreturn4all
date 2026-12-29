import T4A.Money

namespace T4A.Spec

open T4A

private def absInt (x : Int) : Int :=
  if x < 0 then -x else x

/-- Capital Loss Carryover Worksheet (`irs.i1040sd.2025`, p. 11, Lines 1–13;
    `congress.usc26.2026 § 1212(b)`).
    Returns `(shortTermCarryover, longTermCarryover)` carried into the next tax year. -/
def capitalLossCarryover (priorTi priorL7 priorL15 priorL16 priorL21 : Int) : Int × Int :=
  if 0 ≤ priorL21 ∨ (absInt priorL21 ≥ absInt priorL16 ∧ 0 ≤ priorTi) then
    (0, 0)
  else
    let l1 := priorTi
    let l2 := max 0 (-priorL21)
    let l3 := max 0 (l1 + l2)
    let l4 := min l2 l3
    let l5 := if priorL7 < 0 then -priorL7 else 0
    let stCarryover :=
      if priorL7 < 0 then
        let l6 := max 0 priorL15
        let l7 := l4 + l6
        max 0 (l5 - l7)
      else
        0
    let ltCarryover :=
      if priorL15 < 0 then
        let l9 := -priorL15
        let l10 := max 0 priorL7
        let l11 := max 0 (l4 - l5)
        let l12 := l10 + l11
        max 0 (l9 - l12)
      else
        0
    (stCarryover, ltCarryover)

/-- Schedule D Line 21 allowed annual capital loss deduction (`irs.i1040sd.2025`, p. 11;
    `congress.usc26.2026 § 1211(b)`): when combined capital gain/loss (`schdL16`) is negative,
    returns `-min (-schdL16) lossLimit` (where `lossLimit` is `$3,000` or `$1,500` MFS). -/
def capitalLossDeduction (schdL16 lossLimit : Int) : Int :=
  if schdL16 < 0 then -(min (-schdL16) lossLimit) else 0

/-- Both short-term and long-term capital loss carryovers are always non-negative. -/
theorem capitalCarryover_nonneg (priorTi priorL7 priorL15 priorL16 priorL21 : Int) :
    let res := capitalLossCarryover priorTi priorL7 priorL15 priorL16 priorL21
    0 ≤ res.1 ∧ 0 ≤ res.2 := by
  unfold capitalLossCarryover
  dsimp only
  split
  · omega
  · constructor <;> split <;> omega

/-- When prior-year Schedule D Line 21 is non-negative (no net capital loss), both carryovers
    are zero. -/
theorem capitalCarryover_zero_when_no_loss (priorTi priorL7 priorL15 priorL16 priorL21 : Int)
    (h : 0 ≤ priorL21) :
    capitalLossCarryover priorTi priorL7 priorL15 priorL16 priorL21 = (0, 0) := by
  unfold capitalLossCarryover
  simp [h]

/-- Total carryover never exceeds the sum of gross short-term and long-term losses. -/
theorem capitalCarryover_le_gross_losses (priorTi priorL7 priorL15 priorL16 priorL21 : Int) :
    let res := capitalLossCarryover priorTi priorL7 priorL15 priorL16 priorL21
    res.1 + res.2 ≤ max 0 (-priorL7) + max 0 (-priorL15) := by
  unfold capitalLossCarryover
  dsimp only
  split
  · omega
  · split <;> split <;> omega

/-- The magnitude of the annual capital loss deduction lies in `[0, lossLimit]` for any
    non-negative statutory loss limit. -/
theorem capitalLossDeduction_bounds (schdL16 lossLimit : Int) (hlim : 0 ≤ lossLimit) :
    0 ≤ -capitalLossDeduction schdL16 lossLimit ∧
    -capitalLossDeduction schdL16 lossLimit ≤ lossLimit := by
  unfold capitalLossDeduction
  split <;> omega

end T4A.Spec
