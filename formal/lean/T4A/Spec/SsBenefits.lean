import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

/-- Taxable Social Security benefits (`irs.p505.2026`, Worksheet 2-2, p. 33;
    `irs.p915.2025`, pp. 15–16; `congress.usc26.2026 § 86`).
    Computes half of gross Social Security benefits (`divRoundHalfAway ss 2`), compares
    provisional/combined income against `base` and `adjBase`, applies the 50% tier-1 and
    85% tier-2 inclusions (or direct 85% for `mfsTogether = true`), rounds to whole dollars,
    and caps at 85% of gross benefits rounded to whole dollars. -/
def ssBenefitsTaxable (ss otherIncome taxExempt adjustments base adjBase : Int)
    (mfsTogether : Bool) : Int :=
  if ss ≤ 0 then
    0
  else
    let halfSs := divRoundHalfAway ss 2
    let combined := max 0 (halfSs + otherIncome + taxExempt - adjustments)
    if combined ≤ base then
      0
    else
      let cap := roundDollars (divRoundHalfAway (ss * 85) 100)
      if mfsTogether then
        min (roundDollars (divRoundHalfAway (combined * 85) 100)) cap
      else
        let l9 := max 0 (combined - base)
        let tier1Max := divRoundHalfAway (max 0 (adjBase - base) * 50) 100
        let l12 := min (min (divRoundHalfAway (l9 * 50) 100) tier1Max) halfSs
        let l13 := max 0 (combined - adjBase)
        let l14 := divRoundHalfAway (l13 * 85) 100
        let l15 := roundDollars (l12 + l14)
        min l15 cap

/-- Zero or negative gross Social Security benefits yield zero taxable benefits. -/
theorem ssBenefits_zero_when_no_ss (ss otherIncome taxExempt adjustments base adjBase : Int)
    (mfsTogether : Bool) (hss : ss ≤ 0) :
    ssBenefitsTaxable ss otherIncome taxExempt adjustments base adjBase mfsTogether = 0 := by
  simp [ssBenefitsTaxable, hss]

/-- Combined income at or below the base amount yields zero taxable benefits. -/
theorem ssBenefits_zero_below_base (ss otherIncome taxExempt adjustments base adjBase : Int)
    (mfsTogether : Bool)
    (hcomb : max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) ≤ base) :
    ssBenefitsTaxable ss otherIncome taxExempt adjustments base adjBase mfsTogether = 0 := by
  unfold ssBenefitsTaxable
  by_cases hss : ss ≤ 0
  · simp [hss]
  · simp [hss, hcomb]

/-- For non-negative benefits, taxable Social Security is bounded in `[0, cap]` where
    `cap = roundDollars (divRoundHalfAway (ss * 85) 100)`. -/
theorem ssBenefits_bounds (ss otherIncome taxExempt adjustments base adjBase : Int)
    (mfsTogether : Bool) (hss : 0 ≤ ss) :
    let t := ssBenefitsTaxable ss otherIncome taxExempt adjustments base adjBase mfsTogether
    0 ≤ t ∧ t ≤ roundDollars (divRoundHalfAway (ss * 85) 100) := by
  have hcap_nn : 0 ≤ roundDollars (divRoundHalfAway (ss * 85) 100) := by
    apply roundDollars_nonneg
    apply divRoundHalfAway_nonneg (by omega) (by omega)
  unfold ssBenefitsTaxable
  dsimp only
  split
  · exact ⟨by omega, hcap_nn⟩
  · split
    · exact ⟨by omega, hcap_nn⟩
    · split
      · have htier_nn : 0 ≤ roundDollars (divRoundHalfAway
            (max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) * 85) 100) := by
          apply roundDollars_nonneg
          apply divRoundHalfAway_nonneg (by omega) (by omega)
        omega
      · have hhalf_nn : 0 ≤ divRoundHalfAway ss 2 :=
          divRoundHalfAway_nonneg hss (by omega)
        have ht1_nn : 0 ≤ divRoundHalfAway (max 0 (adjBase - base) * 50) 100 :=
          divRoundHalfAway_nonneg (by omega) (by omega)
        have hl12_a_nn : 0 ≤ divRoundHalfAway
            (max 0 (max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) - base) * 50) 100 :=
          divRoundHalfAway_nonneg (by omega) (by omega)
        have hl14_nn : 0 ≤ divRoundHalfAway
            (max 0 (max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) - adjBase) * 85) 100 :=
          divRoundHalfAway_nonneg (by omega) (by omega)
        have hl15_nn : 0 ≤ roundDollars
            (min (min (divRoundHalfAway
                (max 0 (max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) - base) * 50) 100)
              (divRoundHalfAway (max 0 (adjBase - base) * 50) 100))
              (divRoundHalfAway ss 2) +
              divRoundHalfAway
                (max 0 (max 0 (divRoundHalfAway ss 2 + otherIncome + taxExempt - adjustments) - adjBase) * 85) 100) := by
          apply roundDollars_nonneg
          omega
        omega

/-- Taxable Social Security benefits are non-decreasing in `otherIncome` when `0 ≤ ss`. -/
theorem ssBenefits_mono_other_income (ss o₁ o₂ taxExempt adjustments base adjBase : Int)
    (mfsTogether : Bool) (hss : 0 ≤ ss) (hle : o₁ ≤ o₂) :
    ssBenefitsTaxable ss o₁ taxExempt adjustments base adjBase mfsTogether ≤
    ssBenefitsTaxable ss o₂ taxExempt adjustments base adjBase mfsTogether := by
  by_cases hss0 : ss ≤ 0
  · simp [ssBenefitsTaxable, hss0]
  · let halfSs := divRoundHalfAway ss 2
    let c₁ := max 0 (halfSs + o₁ + taxExempt - adjustments)
    let c₂ := max 0 (halfSs + o₂ + taxExempt - adjustments)
    have hc_le : c₁ ≤ c₂ := by omega
    by_cases h1 : c₁ ≤ base
    · have hlhs : ssBenefitsTaxable ss o₁ taxExempt adjustments base adjBase mfsTogether = 0 :=
        ssBenefits_zero_below_base ss o₁ taxExempt adjustments base adjBase mfsTogether h1
      have hrhs := (ssBenefits_bounds ss o₂ taxExempt adjustments base adjBase mfsTogether hss).1
      omega
    · have h2 : ¬ c₂ ≤ base := by omega
      unfold ssBenefitsTaxable
      simp only [hss0, ↓reduceIte]
      change (if c₁ ≤ base then _ else _) ≤ (if c₂ ≤ base then _ else _)
      simp only [h1, h2, ↓reduceIte]
      split
      · have hm : divRoundHalfAway (c₁ * 85) 100 ≤ divRoundHalfAway (c₂ * 85) 100 :=
          divRoundHalfAway_mono (by omega) (by omega)
        have hrm : roundDollars (divRoundHalfAway (c₁ * 85) 100) ≤
            roundDollars (divRoundHalfAway (c₂ * 85) 100) := roundDollars_mono hm
        change min (roundDollars (divRoundHalfAway (c₁ * 85) 100)) _ ≤
            min (roundDollars (divRoundHalfAway (c₂ * 85) 100)) _
        omega
      · have h50 : divRoundHalfAway (max 0 (c₁ - base) * 50) 100 ≤
            divRoundHalfAway (max 0 (c₂ - base) * 50) 100 :=
          divRoundHalfAway_mono (by omega) (by omega)
        have h85 : divRoundHalfAway (max 0 (c₁ - adjBase) * 85) 100 ≤
            divRoundHalfAway (max 0 (c₂ - adjBase) * 85) 100 :=
          divRoundHalfAway_mono (by omega) (by omega)
        have hsum :
            min (min (divRoundHalfAway (max 0 (c₁ - base) * 50) 100)
              (divRoundHalfAway (max 0 (adjBase - base) * 50) 100)) halfSs +
              divRoundHalfAway (max 0 (c₁ - adjBase) * 85) 100 ≤
            min (min (divRoundHalfAway (max 0 (c₂ - base) * 50) 100)
              (divRoundHalfAway (max 0 (adjBase - base) * 50) 100)) halfSs +
              divRoundHalfAway (max 0 (c₂ - adjBase) * 85) 100 := by
          omega
        have hrm := roundDollars_mono hsum
        change min (roundDollars
              (min (min (divRoundHalfAway (max 0 (c₁ - base) * 50) 100)
                (divRoundHalfAway (max 0 (adjBase - base) * 50) 100)) halfSs +
                divRoundHalfAway (max 0 (c₁ - adjBase) * 85) 100)) _ ≤
            min (roundDollars
              (min (min (divRoundHalfAway (max 0 (c₂ - base) * 50) 100)
                (divRoundHalfAway (max 0 (adjBase - base) * 50) 100)) halfSs +
                divRoundHalfAway (max 0 (c₂ - adjBase) * 85) 100)) _
        omega

end T4A.Spec
