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

/-! ### Form 1040 nonrefundable credit cap, refund/owed conservation, and mutual exclusion

Primary sources: `irs.f1040.2025` pp. 1–2 (Lines 18, 21–24, 33–38); `irs.dft.f1040.2026`;
`irs.f1040es.2026` pp. 10–12; `irs.p505.2026` pp. 31–39. -/

/-- Form 1040 Line 22: tax after nonrefundable credits (`max 0 (l18 - l21)`). -/
def f1040AfterCredits (taxBeforeCredits nonrefCredits : Int) : Int :=
  max 0 (taxBeforeCredits - nonrefCredits)

/-- Nonrefundable credits actually applied against Form 1040 Line 18 tax (`l18 - l22`). -/
def f1040AppliedNonrefCredits (taxBeforeCredits nonrefCredits : Int) : Int :=
  taxBeforeCredits - f1040AfterCredits taxBeforeCredits nonrefCredits

/-- Form 1040 Line 24: total tax (`l22 + l23`). -/
def f1040TotalTax (taxBeforeCredits nonrefCredits otherTaxes : Int) : Int :=
  f1040AfterCredits taxBeforeCredits nonrefCredits + otherTaxes

/-- Form 1040 Line 34: amount overpaid (`max 0 (l33 - l24)`). -/
def f1040Overpaid (totalPayments totalTax : Int) : Int :=
  max 0 (totalPayments - totalTax)

/-- Form 1040 Line 36: overpayment applied to next year's estimated tax
    (`min (max 0 requested) (max 0 (l34 - l38))`). -/
def f1040AppliedEst (overpaid penalty requestedApply : Int) : Int :=
  min (max 0 requestedApply) (max 0 (overpaid - penalty))

/-- Form 1040 Line 35a: amount refunded to taxpayer (`max 0 (l34 - l38 - l36)`). -/
def f1040Refund (overpaid penalty appliedEst : Int) : Int :=
  max 0 (overpaid - penalty - appliedEst)

/-- Form 1040 Line 37: amount you owe (`max 0 (l24 + l38 - l33)`). -/
def f1040AmountOwed (totalTax penalty totalPayments : Int) : Int :=
  max 0 (totalTax + penalty - totalPayments)

/-- Nonrefundable credits cannot reduce Form 1040 Line 22 below zero, and the applied
    portion equals `min taxBeforeCredits nonrefCredits`. -/
theorem f1040_nonref_credit_cap (taxBeforeCredits nonrefCredits : Int)
    (ht : 0 ≤ taxBeforeCredits) (hc : 0 ≤ nonrefCredits) :
    let l22 := f1040AfterCredits taxBeforeCredits nonrefCredits
    let applied := f1040AppliedNonrefCredits taxBeforeCredits nonrefCredits
    0 ≤ l22 ∧ l22 ≤ taxBeforeCredits ∧ applied = min taxBeforeCredits nonrefCredits := by
  dsimp only [f1040AppliedNonrefCredits, f1040AfterCredits]
  omega

/-- Exact Form 1040 balance conservation: `(refund + applied) - owed = totalPayments - (totalTax + penalty)`. -/
theorem f1040_refund_owed_conservation (totalTax penalty totalPayments requestedApply : Int)
    (hpen : 0 ≤ penalty) :
    let overpaid := f1040Overpaid totalPayments totalTax
    let applied := f1040AppliedEst overpaid penalty requestedApply
    let refund := f1040Refund overpaid penalty applied
    let owed := f1040AmountOwed totalTax penalty totalPayments
    (refund + applied) - owed = totalPayments - (totalTax + penalty) := by
  unfold f1040Overpaid f1040AppliedEst f1040Refund f1040AmountOwed
  dsimp only
  omega

/-- Form 1040 refund/applied-estimated-tax and amount owed are non-negative and mutually exclusive. -/
theorem f1040_refund_owed_mutual_exclusion (totalTax penalty totalPayments requestedApply : Int)
    (hpen : 0 ≤ penalty) :
    let overpaid := f1040Overpaid totalPayments totalTax
    let applied := f1040AppliedEst overpaid penalty requestedApply
    let refund := f1040Refund overpaid penalty applied
    let owed := f1040AmountOwed totalTax penalty totalPayments
    0 ≤ refund ∧ 0 ≤ applied ∧ 0 ≤ owed ∧ ((refund = 0 ∧ applied = 0) ∨ owed = 0) := by
  unfold f1040Overpaid f1040AppliedEst f1040Refund f1040AmountOwed
  dsimp only
  omega

/-! ### Schedule SE (92.35% net earnings, Social Security wage base cap, 50% deduction)

Primary sources: `irs.f1040sse.2025` Lines 4a, 10–13; `irs.i1040sse.2025`;
`irs.f1040es.2026` pp. 2, 9; `irs.p505.2026` pp. 2, 23–24;
`congress.usc26.2026 §§ 1401, 1402(a)(12), 164(f)`. -/

/-- Schedule SE Line 4a: net earnings from self-employment (`92.35%` of nonnegative net profit,
    rounded to whole dollars, zeroed if below the `$400` statutory filing threshold). -/
def schSeNetEarnings (netProfit : Int) : Int :=
  let ne := roundDollars (divRoundHalfAway (max 0 netProfit * 9235) 10000)
  if ne < 40000 then 0 else ne

/-- Schedule SE Line 10: Social Security SE tax (`12.4%` up to remaining `ssWageBase - w2SsWages`). -/
def schSeSsTax (l4a w2SsWages ssWageBase : Int) : Int :=
  if l4a ≤ 0 then 0
  else
    let room := max 0 (ssWageBase - w2SsWages)
    roundDollars (divRoundHalfAway (min l4a room * 124) 1000)

/-- Schedule SE Line 11: Medicare SE tax (`2.9%` on all net earnings from self-employment). -/
def schSeMedicareTax (l4a : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 l4a * 29) 1000)

/-- Schedule SE Line 12: total self-employment tax (`l10 + l11`). -/
def schSeTotalTax (netProfit w2SsWages ssWageBase : Int) : Int :=
  let l4a := schSeNetEarnings netProfit
  schSeSsTax l4a w2SsWages ssWageBase + schSeMedicareTax l4a

/-- Schedule SE Line 13: deductible part of self-employment tax (`50%` of `l12`, whole dollars). -/
def schSeDeduction (l12 : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 l12) 2)

/-- Schedule SE net earnings are always non-negative. -/
theorem schSeNetEarnings_nonneg (netProfit : Int) :
    0 ≤ schSeNetEarnings netProfit := by
  unfold schSeNetEarnings
  dsimp only
  split
  · omega
  · omega

/-- Net earnings below `$400` (`40000` cents) produce zero Schedule SE Line 4a earnings. -/
theorem schSeNetEarnings_zero_below_min (netProfit : Int)
    (hlt : roundDollars (divRoundHalfAway (max 0 netProfit * 9235) 10000) < 40000) :
    schSeNetEarnings netProfit = 0 := by
  unfold schSeNetEarnings
  simp [hlt]

/-- Social Security SE tax is non-negative and capped by both the remaining wage base room
    and the full statutory Social Security wage base. -/
theorem schSeSsTax_capped_by_wage_base (l4a w2SsWages ssWageBase : Int)
    (hbase : 0 ≤ ssWageBase) (hw2 : 0 ≤ w2SsWages) :
    let tax := schSeSsTax l4a w2SsWages ssWageBase
    0 ≤ tax ∧
    tax ≤ roundDollars (divRoundHalfAway (max 0 (ssWageBase - w2SsWages) * 124) 1000) ∧
    tax ≤ roundDollars (divRoundHalfAway (ssWageBase * 124) 1000) := by
  have hroom_nn : 0 ≤ roundDollars (divRoundHalfAway (max 0 (ssWageBase - w2SsWages) * 124) 1000) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hbase_nn : 0 ≤ roundDollars (divRoundHalfAway (ssWageBase * 124) 1000) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hroom_le_base :
      roundDollars (divRoundHalfAway (max 0 (ssWageBase - w2SsWages) * 124) 1000) ≤
      roundDollars (divRoundHalfAway (ssWageBase * 124) 1000) := by
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
    omega
  unfold schSeSsTax
  dsimp only
  split
  · exact ⟨by omega, hroom_nn, hbase_nn⟩
  · have htax_nn : 0 ≤ roundDollars (divRoundHalfAway (min l4a (max 0 (ssWageBase - w2SsWages)) * 124) 1000) :=
      roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
    have htax_le_room :
        roundDollars (divRoundHalfAway (min l4a (max 0 (ssWageBase - w2SsWages)) * 124) 1000) ≤
        roundDollars (divRoundHalfAway (max 0 (ssWageBase - w2SsWages) * 124) 1000) := by
      apply roundDollars_mono
      apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
      omega
    exact ⟨htax_nn, htax_le_room, by omega⟩

/-- When W-2 Social Security wages already meet or exceed the SS wage base, SS SE tax is zero. -/
theorem schSeSsTax_zero_when_w2_at_cap (l4a w2SsWages ssWageBase : Int)
    (hcap : ssWageBase ≤ w2SsWages) :
    schSeSsTax l4a w2SsWages ssWageBase = 0 := by
  unfold schSeSsTax
  dsimp only
  split
  · rfl
  · have hroom : max 0 (ssWageBase - w2SsWages) = 0 := by omega
    have hmin : min l4a (max 0 (ssWageBase - w2SsWages)) = 0 := by omega
    simp only [hmin, Int.zero_mul]
    rw [divRoundHalfAway_zero 1000 (by omega), roundDollars_zero]

/-- Schedule SE Line 13 deductible half is non-negative and, for whole-dollar Line 12 amounts,
    satisfies `l12 ≤ 2 * l13 ≤ l12 + 100` (half-dollar rounds up by at most `$0.50`). -/
theorem schSeDeduction_bounds (l12 : Int) :
    0 ≤ schSeDeduction l12 ∧
    (0 ≤ l12 ∧ l12 % 100 = 0 → l12 ≤ 2 * schSeDeduction l12 ∧ 2 * schSeDeduction l12 ≤ l12 + 100) := by
  constructor
  · unfold schSeDeduction
    exact roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  · rintro ⟨hl12, hmod⟩
    unfold schSeDeduction
    have hmax : max 0 l12 = l12 := by omega
    rw [hmax]
    have hd_nn : 0 ≤ divRoundHalfAway l12 2 := divRoundHalfAway_nonneg hl12 (by omega)
    have hhalf := divRoundHalfAway_exact_nonneg hl12 (by omega : 0 < (2 : Int))
    have hrd := (roundDollars_exact (divRoundHalfAway l12 2)).2.1 hd_nn
    have hrd_mod := (roundDollars_exact (divRoundHalfAway l12 2)).1
    omega

/-! ### Form 8960 Net Investment Income Tax (3.8%)

Primary sources: `irs.f8960.2025` Lines 12–17; `irs.i8960.2025`;
`irs.p505.2026` p. 34; `congress.usc26.2026 § 1411`. -/

/-- Form 8960 Line 17: `3.8%` of `min(NII, max(0, MAGI - threshold))`, rounded to whole dollars. -/
def f8960NiitTax (nii magi threshold : Int) : Int :=
  if nii ≤ 0 then 0
  else roundDollars (divRoundHalfAway (min nii (max 0 (magi - threshold)) * 38) 1000)

/-- Form 8960 NIIT is non-negative and bounded above by `3.8%` of NII and `3.8%` of MAGI excess. -/
theorem f8960Niit_bounds (nii magi threshold : Int) :
    let tax := f8960NiitTax nii magi threshold
    0 ≤ tax ∧
    tax ≤ roundDollars (divRoundHalfAway (max 0 nii * 38) 1000) ∧
    tax ≤ roundDollars (divRoundHalfAway (max 0 (magi - threshold) * 38) 1000) := by
  have hnii_nn : 0 ≤ roundDollars (divRoundHalfAway (max 0 nii * 38) 1000) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hex_nn : 0 ≤ roundDollars (divRoundHalfAway (max 0 (magi - threshold) * 38) 1000) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  unfold f8960NiitTax
  dsimp only
  split
  · exact ⟨by omega, hnii_nn, hex_nn⟩
  · have htax_nn : 0 ≤ roundDollars (divRoundHalfAway (min nii (max 0 (magi - threshold)) * 38) 1000) :=
      roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
    have hle_nii :
        roundDollars (divRoundHalfAway (min nii (max 0 (magi - threshold)) * 38) 1000) ≤
        roundDollars (divRoundHalfAway (max 0 nii * 38) 1000) := by
      apply roundDollars_mono
      apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
      omega
    have hle_ex :
        roundDollars (divRoundHalfAway (min nii (max 0 (magi - threshold)) * 38) 1000) ≤
        roundDollars (divRoundHalfAway (max 0 (magi - threshold) * 38) 1000) := by
      apply roundDollars_mono
      apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
      omega
    exact ⟨htax_nn, hle_nii, hle_ex⟩

/-- When MAGI does not exceed the filing-status threshold, NIIT is zero. -/
theorem f8960Niit_zero_below_threshold (nii magi threshold : Int) (hmagi : magi ≤ threshold) :
    f8960NiitTax nii magi threshold = 0 := by
  unfold f8960NiitTax
  split
  · rfl
  · have hmin : min nii (max 0 (magi - threshold)) = 0 := by omega
    simp only [hmin, Int.zero_mul]
    rw [divRoundHalfAway_zero 1000 (by omega), roundDollars_zero]

/-- Form 8960 NIIT is non-decreasing in net investment income. -/
theorem f8960Niit_mono_nii (nii₁ nii₂ magi threshold : Int) (hle : nii₁ ≤ nii₂) :
    f8960NiitTax nii₁ magi threshold ≤ f8960NiitTax nii₂ magi threshold := by
  by_cases h1 : nii₁ ≤ 0
  · have hlhs : f8960NiitTax nii₁ magi threshold = 0 := by unfold f8960NiitTax; simp [h1]
    have hrhs := (f8960Niit_bounds nii₂ magi threshold).1
    omega
  · have h2 : ¬ nii₂ ≤ 0 := by omega
    unfold f8960NiitTax
    simp only [h1, h2, ↓reduceIte]
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
    omega

/-- Form 8960 NIIT is non-decreasing in MAGI. -/
theorem f8960Niit_mono_magi (nii magi₁ magi₂ threshold : Int) (hle : magi₁ ≤ magi₂) :
    f8960NiitTax nii magi₁ threshold ≤ f8960NiitTax nii magi₂ threshold := by
  unfold f8960NiitTax
  split
  · omega
  · apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (1000 : Int))
    omega

/-! ### Form 1040-X Amended Return Reconciliation

Primary sources: `irs.f1040x.2025` pp. 1–2; `irs.i1040x.2025` pp. 7–10;
`irs.dft.f1040x.2026` pp. 2–3; `irs.dft.i1040x.2026`. -/

/-- Form 1040-X Column B net change (`Column C - Column A`). -/
def f1040xColB (colA colC : Int) : Int :=
  colC - colA

/-- Form 1040-X Line 19: amount available to pay additional tax (`totalPayments - priorOverpayment`). -/
def f1040xLine19 (totalPayments priorOverpayment : Int) : Int :=
  totalPayments - priorOverpayment

/-- Form 1040-X Line 20: amount you owe (`max 0 (totalTaxC - Line 19)`). -/
def f1040xAmountOwed (totalTaxC totalPayments priorOverpayment : Int) : Int :=
  max 0 (totalTaxC - f1040xLine19 totalPayments priorOverpayment)

/-- Form 1040-X Line 21: overpayment (`max 0 (Line 19 - totalTaxC)`). -/
def f1040xOverpayment (totalTaxC totalPayments priorOverpayment : Int) : Int :=
  max 0 (f1040xLine19 totalPayments priorOverpayment - totalTaxC)

/-- Form 1040-X Line 23: overpayment applied to next year's estimated tax. -/
def f1040xAppliedEst (overpayment requestedApply : Int) : Int :=
  min (max 0 requestedApply) overpayment

/-- Form 1040-X Line 22: refund (`max 0 (Line 21 - Line 23)`). -/
def f1040xRefund (overpayment appliedEst : Int) : Int :=
  max 0 (overpayment - appliedEst)

/-- Column identity: `colA + colB = colC` and `colB = colC - colA`. -/
theorem f1040x_col_identity (colA colC : Int) :
    colA + f1040xColB colA colC = colC ∧ f1040xColB colA colC = colC - colA := by
  unfold f1040xColB
  omega

/-- Amount owed (Line 20) and overpayment (Line 21) are non-negative, mutually exclusive,
    and satisfy `overpay - owed = Line 19 - totalTaxC`. -/
theorem f1040x_balance_mutual_exclusion (totalTaxC totalPayments priorOverpayment : Int) :
    let owed := f1040xAmountOwed totalTaxC totalPayments priorOverpayment
    let overpay := f1040xOverpayment totalTaxC totalPayments priorOverpayment
    0 ≤ owed ∧ 0 ≤ overpay ∧ (owed = 0 ∨ overpay = 0) ∧
    overpay - owed = f1040xLine19 totalPayments priorOverpayment - totalTaxC := by
  unfold f1040xAmountOwed f1040xOverpayment
  dsimp only
  omega

/-- Overpayment split conservation: `refund + applied = overpay` with both parts non-negative. -/
theorem f1040x_overpayment_split_conservation (overpay requestedApply : Int) (hov : 0 ≤ overpay) :
    let applied := f1040xAppliedEst overpay requestedApply
    let refund := f1040xRefund overpay applied
    refund + applied = overpay ∧ 0 ≤ refund ∧ 0 ≤ applied := by
  unfold f1040xAppliedEst f1040xRefund
  dsimp only
  omega

end T4A.Spec
