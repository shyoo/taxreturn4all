import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

private theorem tdiv_mono_nonneg {a b d : Int} (ha : 0 ≤ a) (hab : a ≤ b) (hd : 0 < d) :
    a.tdiv d ≤ b.tdiv d := by
  by_cases hle : a.tdiv d ≤ b.tdiv d
  · exact hle
  · have hge : b.tdiv d + 1 ≤ a.tdiv d := by omega
    have hmul : d * (b.tdiv d + 1) ≤ d * a.tdiv d :=
      Int.mul_le_mul_of_nonneg_left hge (by omega)
    rw [Int.mul_add, Int.mul_one] at hmul
    have hda : d * a.tdiv d + a.tmod d = a := Int.mul_tdiv_add_tmod a d
    have hdb : d * b.tdiv d + b.tmod d = b := Int.mul_tdiv_add_tmod b d
    have hra : 0 ≤ a.tmod d := Int.tmod_nonneg d ha
    have hrb : b.tmod d < d := Int.tmod_lt_of_pos b hd
    omega

/-- Schedule 8812 Line 11 Child Tax Credit phaseout reduction
    (`congress.usc26.2026 § 24(b)`; `congress.pl119-21.2025 § 70104`, pp. 90–91;
    `irs.rp-25-32.2025 § 4.05`, p. 14; `irs.f1040s8.2025`):
    `$reductionPerStep` for each `$step` (or fraction thereof) of MAGI exceeding `threshold`,
    computed via integer ceiling division `(excess + step - 1).tdiv step`. -/
def ctcPhaseout (magi threshold step reductionPerStep : Int) : Int :=
  let excess := max 0 (magi - threshold)
  if excess ≤ 0 ∨ step ≤ 0 then 0
  else ((excess + step - 1).tdiv step) * reductionPerStep

/-- Schedule 8812 Line 12: tentative credits after phaseout (`max 0 (l8 - l11)`). -/
def ctcAfterPhaseout (l8 magi threshold step reductionPerStep : Int) : Int :=
  max 0 (l8 - ctcPhaseout magi threshold step reductionPerStep)

/-- Schedule 8812 Line 14: nonrefundable Child Tax Credit / ODC (`min l12 (max 0 taxLimit)`). -/
def ctcNonrefundable (l8 magi threshold step reductionPerStep taxLimit : Int) : Int :=
  min (ctcAfterPhaseout l8 magi threshold step reductionPerStep) (max 0 taxLimit)

/-- Schedule 8812 Line 27: refundable Additional Child Tax Credit
    (`congress.usc26.2026 § 24(d)`; `congress.pl119-21.2025 § 70104`; `irs.f1040s8.2025`;
    `irs.i1040s8.2025`). Caps unused CTC at `ctcCount * maxPerChild` and limits to 15% of
    earned income above `earnedFloor` (or `max pct15 altTax` when `3 ≤ ctcCount`). -/
def actcRefundable (ctcCount unusedCtc maxPerChild earned earnedFloor altTax : Int) : Int :=
  if ctcCount ≤ 0 ∨ unusedCtc ≤ 0 then 0
  else
    let cap1 := min unusedCtc (ctcCount * maxPerChild)
    let pct15 := roundDollars (divRoundHalfAway (max 0 (earned - earnedFloor) * 15) 100)
    let earnedLimit := if 3 ≤ ctcCount then max pct15 (max 0 altTax) else pct15
    max 0 (min cap1 earnedLimit)

/-- Statutory Earned Income Tax Credit parameters (`congress.usc26.2026 § 32`;
    `irs.rp-25-32.2025 § 4.06(1)-(2)`, pp. 14–15; `irs.p596.2025`, p. 17). -/
structure EitcParams where
  creditRateNum   : Int
  creditRateDen   : Int
  maxCredit       : Int
  phaseoutStart   : Int
  phaseoutRateNum : Int
  phaseoutRateDen : Int
  deriving Repr, BEq

def EitcParams.valid (p : EitcParams) : Prop :=
  0 ≤ p.creditRateNum ∧ 0 < p.creditRateDen ∧
  0 ≤ p.maxCredit ∧
  0 ≤ p.phaseoutRateNum ∧ 0 < p.phaseoutRateDen

/-- Statutory Earned Income Tax Credit phase-in / plateau / phaseout formula
    (`congress.usc26.2026 § 32`; `irs.rp-25-32.2025 § 4.06(1)-(2)`, pp. 14–15). -/
def statutoryEitc (p : EitcParams) (earned agi : Int) : Int :=
  let earnedPos := max 0 earned
  if earnedPos = 0 then 0
  else
    let phaseIn :=
      min (roundDollars (divRoundHalfAway (earnedPos * p.creditRateNum) p.creditRateDen))
        p.maxCredit
    let phaseoutBase := max agi earnedPos
    let reduction :=
      roundDollars (divRoundHalfAway (max 0 (phaseoutBase - p.phaseoutStart) * p.phaseoutRateNum)
        p.phaseoutRateDen)
    max 0 (phaseIn - reduction)

private theorem ctcPhaseout_nonneg (magi threshold step reductionPerStep : Int)
    (hstep : 0 < step) (hred : 0 ≤ reductionPerStep) :
    0 ≤ ctcPhaseout magi threshold step reductionPerStep := by
  unfold ctcPhaseout
  dsimp only
  split
  · omega
  · have hnum : 0 ≤ max 0 (magi - threshold) + step - 1 := by omega
    have hq : 0 ≤ (max 0 (magi - threshold) + step - 1).tdiv step :=
      Int.tdiv_nonneg hnum (by omega)
    exact Int.mul_nonneg hq hred

private theorem ctcPhaseout_mono_magi {magi₁ magi₂ threshold step reductionPerStep : Int}
    (hstep : 0 < step) (hred : 0 ≤ reductionPerStep) (hmagi : magi₁ ≤ magi₂) :
    ctcPhaseout magi₁ threshold step reductionPerStep ≤
    ctcPhaseout magi₂ threshold step reductionPerStep := by
  by_cases h1 : max 0 (magi₁ - threshold) ≤ 0
  · have hlhs : ctcPhaseout magi₁ threshold step reductionPerStep = 0 := by
      unfold ctcPhaseout
      simp [h1]
    have hrhs := ctcPhaseout_nonneg magi₂ threshold step reductionPerStep hstep hred
    omega
  · have h2 : ¬ (max 0 (magi₂ - threshold) ≤ 0 ∨ step ≤ 0) := by omega
    have h1' : ¬ (max 0 (magi₁ - threshold) ≤ 0 ∨ step ≤ 0) := by omega
    unfold ctcPhaseout
    simp only [h1', h2, ↓reduceIte]
    have hq : (max 0 (magi₁ - threshold) + step - 1).tdiv step ≤
        (max 0 (magi₂ - threshold) + step - 1).tdiv step :=
      tdiv_mono_nonneg (by omega) (by omega) hstep
    exact Int.mul_le_mul_of_nonneg_right hq hred

/-- Schedule 8812 nonrefundable CTC monotonicity chain: `0 ≤ l14 ≤ l12 ≤ l8`. -/
theorem ctc_bounds (l8 magi threshold step reductionPerStep taxLimit : Int)
    (hl8 : 0 ≤ l8) (hstep : 0 < step) (hred : 0 ≤ reductionPerStep) :
    let l12 := ctcAfterPhaseout l8 magi threshold step reductionPerStep
    let l14 := ctcNonrefundable l8 magi threshold step reductionPerStep taxLimit
    0 ≤ l14 ∧ l14 ≤ l12 ∧ l12 ≤ l8 := by
  have hp := ctcPhaseout_nonneg magi threshold step reductionPerStep hstep hred
  unfold ctcNonrefundable ctcAfterPhaseout
  omega

/-- Nonrefundable Child Tax Credit is non-increasing in MAGI. -/
theorem ctc_anti_mono_magi (l8 magi₁ magi₂ threshold step reductionPerStep taxLimit : Int)
    (hstep : 0 < step) (hred : 0 ≤ reductionPerStep) (hmagi : magi₁ ≤ magi₂) :
    ctcNonrefundable l8 magi₂ threshold step reductionPerStep taxLimit ≤
    ctcNonrefundable l8 magi₁ threshold step reductionPerStep taxLimit := by
  have hm := ctcPhaseout_mono_magi (threshold := threshold) hstep hred hmagi
  unfold ctcNonrefundable ctcAfterPhaseout
  omega

/-- Refundable Additional Child Tax Credit is bounded in `[0, min unusedCtc (ctcCount * maxPerChild)]`. -/
theorem actc_bounds (ctcCount unusedCtc maxPerChild earned earnedFloor altTax : Int)
    (hcnt : 0 ≤ ctcCount) (hunused : 0 ≤ unusedCtc) (hmax : 0 ≤ maxPerChild) :
    let actc := actcRefundable ctcCount unusedCtc maxPerChild earned earnedFloor altTax
    0 ≤ actc ∧ actc ≤ min unusedCtc (ctcCount * maxPerChild) := by
  have hprod : 0 ≤ ctcCount * maxPerChild := Int.mul_nonneg hcnt hmax
  unfold actcRefundable
  dsimp only
  split
  · omega
  · omega

/-- Statutory EITC is bounded in `[0, p.maxCredit]`. -/
theorem eitc_bounds (p : EitcParams) (hp : p.valid) (earned agi : Int) :
    0 ≤ statutoryEitc p earned agi ∧ statutoryEitc p earned agi ≤ p.maxCredit := by
  rcases hp with ⟨_, _, hmax, hprn, hprd⟩
  unfold statutoryEitc
  dsimp only
  split
  · exact ⟨by omega, hmax⟩
  · have hred : 0 ≤ roundDollars
        (divRoundHalfAway (max 0 (max agi (max 0 earned) - p.phaseoutStart) * p.phaseoutRateNum)
          p.phaseoutRateDen) :=
      roundDollars_nonneg
        (divRoundHalfAway_nonneg (Int.mul_nonneg (by omega) hprn) hprd)
    omega

/-- Statutory EITC is zero when earned income is zero or negative. -/
theorem eitc_zero_when_zero_earned (p : EitcParams) (earned agi : Int) (he : earned ≤ 0) :
    statutoryEitc p earned agi = 0 := by
  unfold statutoryEitc
  have hmax : max 0 earned = 0 := by omega
  simp [hmax]

/-- Statutory EITC is non-increasing in AGI. -/
theorem eitc_anti_mono_agi (p : EitcParams) (hp : p.valid) (earned agi₁ agi₂ : Int)
    (hagi : agi₁ ≤ agi₂) :
    statutoryEitc p earned agi₂ ≤ statutoryEitc p earned agi₁ := by
  rcases hp with ⟨_, _, _, hprn, hprd⟩
  unfold statutoryEitc
  dsimp only
  split
  · omega
  · have hmul : max 0 (max agi₁ (max 0 earned) - p.phaseoutStart) * p.phaseoutRateNum ≤
        max 0 (max agi₂ (max 0 earned) - p.phaseoutStart) * p.phaseoutRateNum :=
      Int.mul_le_mul_of_nonneg_right (by omega) hprn
    have hdiv := divRoundHalfAway_mono hmul hprd
    have hrd := roundDollars_mono hdiv
    omega

end T4A.Spec
