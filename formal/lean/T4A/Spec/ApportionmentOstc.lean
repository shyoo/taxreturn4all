import T4A.Money

namespace T4A.Spec

open T4A

/-- Clamped state PY/NR apportionment ratio scaled by `scale = 10^decimal_places`
    (`crates/t4a-states-common/src/apportionment.rs`; `ildor.il1040i.2025`,
    `va-tax.i760.2025`, `nj-dot.nj1040i.2025`).
    Returns `0` when `stateInc ≤ 0`, `totalInc ≤ 0`, or `scale ≤ 0`; otherwise rounds
    `stateInc * scale / totalInc` half away from zero and clamps to `[0, scale]`. -/
def apportionmentRatioCapped (stateInc totalInc scale : Int) : Int :=
  if stateInc ≤ 0 ∨ totalInc ≤ 0 ∨ scale ≤ 0 then 0
  else min scale (max 0 (divRoundHalfAway (stateInc * scale) totalInc))

/-- Home-state tax attributable to double-taxed out-of-state income for proportional
    Other-State Tax Credit (`crates/t4a-states-common/src/ostc.rs`; `ildor.il1040i.2025`,
    `va-tax.i760.2025`, `nj-dot.nj1040i.2025`).
    Multiplies `homeTax` by the clamped rounded ratio and rounds once to whole dollars
    (`divRoundHalfAway (tax * r) (scale * 100) * 100`), matching `mul_rate_dollars_cents`. -/
def ostcHomeLimit (otherQual homeBase homeTax scale : Int) : Int :=
  let base := max 0 homeBase
  let tax := max 0 homeTax
  let qual := min (max 0 otherQual) base
  if qual = 0 ∨ base = 0 ∨ tax = 0 ∨ scale ≤ 0 then 0
  else
    let r := apportionmentRatioCapped qual base scale
    divRoundHalfAway (tax * r) (scale * 100) * 100

/-- Proportional Other-State Tax Credit (`crates/t4a-states-common/src/ostc.rs`;
    `ildor.il1040i.2025`, `va-tax.i760.2025`, `nj-dot.nj1040i.2025`):
    `min(otherPaid, homeLimit, homeTax)` when all inputs are positive, else `0`. -/
def ostcCredit (otherQual homeBase homeTax otherPaid scale : Int) : Int :=
  let base := max 0 homeBase
  let tax := max 0 homeTax
  let paid := max 0 otherPaid
  let qual := min (max 0 otherQual) base
  if qual = 0 ∨ base = 0 ∨ tax = 0 ∨ paid = 0 ∨ scale ≤ 0 then 0
  else
    let homeLimit := ostcHomeLimit otherQual homeBase homeTax scale
    max 0 (min paid (min homeLimit tax))

/-- The clamped apportionment ratio is always bounded in `[0, scale]`. -/
theorem apportionment_bounds (stateInc totalInc scale : Int) (hscale : 0 ≤ scale) :
    let r := apportionmentRatioCapped stateInc totalInc scale
    0 ≤ r ∧ r ≤ scale := by
  unfold apportionmentRatioCapped
  dsimp only
  split <;> omega

private theorem ostcHomeLimit_nonneg (otherQual homeBase homeTax scale : Int) :
    0 ≤ ostcHomeLimit otherQual homeBase homeTax scale := by
  unfold ostcHomeLimit
  dsimp only
  split
  · omega
  · have hscale : 0 < scale := by omega
    have hr := (apportionment_bounds (min (max 0 otherQual) (max 0 homeBase))
      (max 0 homeBase) scale (by omega)).1
    have hmul : 0 ≤ max 0 homeTax *
        apportionmentRatioCapped (min (max 0 otherQual) (max 0 homeBase)) (max 0 homeBase) scale :=
      Int.mul_nonneg (by omega) hr
    have hdiv := divRoundHalfAway_nonneg hmul (by omega : 0 < scale * 100)
    omega

/-- Proportional OSTC is bounded in `[0, min otherPaid (min homeLimit homeTax)]`. -/
theorem ostc_bounds (otherQual homeBase homeTax otherPaid scale : Int)
    (htax : 0 ≤ homeTax) (hpaid : 0 ≤ otherPaid) :
    let c := ostcCredit otherQual homeBase homeTax otherPaid scale
    let homeLimit := ostcHomeLimit otherQual homeBase homeTax scale
    0 ≤ c ∧ c ≤ min otherPaid (min homeLimit homeTax) := by
  have hlim := ostcHomeLimit_nonneg otherQual homeBase homeTax scale
  unfold ostcCredit
  dsimp only
  split <;> omega

end T4A.Spec
