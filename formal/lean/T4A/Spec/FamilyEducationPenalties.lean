import T4A.Money

namespace T4A.Spec

open T4A

private theorem divRoundHalfAway_nonneg_mul {a b d : Int} (ha : 0 ≤ a) (hb : 0 ≤ b) (hd : 0 < d) :
    0 ≤ divRoundHalfAway (a * b) d :=
  divRoundHalfAway_nonneg (Int.mul_nonneg ha hb) hd

private theorem divRoundHalfAway_scale_bound (x r scale : Int)
    (hx : 0 ≤ x) (hwhole : x % 100 = 0) (hr : r ≤ scale) (hs : 0 < scale) :
    divRoundHalfAway (x * r) (scale * 100) * 100 ≤ x := by
  have hk : x = (x / 100) * 100 := by omega
  have hmul : x * r ≤ x * scale := Int.mul_le_mul_of_nonneg_left hr hx
  have hm := divRoundHalfAway_mono hmul (by omega : 0 < scale * 100)
  have heq : x * scale = (x / 100) * (scale * 100) := by
    calc x * scale = ((x / 100) * 100) * scale := by rw [← hk]
      _ = (x / 100) * (scale * 100) := by
        rw [Int.mul_assoc, Int.mul_comm 100 scale]
  rw [heq, divRoundHalfAway_mul_cancel (x / 100) (scale * 100) (by omega)] at hm
  omega

/-! ### Form 2441 — Child and Dependent Care Credit

Primary sources: `congress.usc26.2026 §§ 21, 129`;
`congress.pl119-21.2025 §§ 70404–70405` pp. 144–145;
`irs.dft.f2441.2026` pp. 1–2; `irs.dft.i2441.2026` pp. 1–7. -/

/-- Form 2441 Line 27: statutory expense limit (`$3,000` for 1 QP, `$6,000` for 2+ QPs). -/
def f2441ExpenseLimit (qpCount : Int) : Int :=
  if 2 ≤ qpCount then 600000
  else if qpCount = 1 then 300000
  else 0

/-- Form 2441 Line 3 / Line 31: allowable qualifying expenses net of excluded benefits. -/
def f2441AllowableExpenses (qpCount expenses excludedBenefits : Int) : Int :=
  min (max 0 expenses) (max 0 (f2441ExpenseLimit qpCount - max 0 excludedBenefits))

/-- Form 2441 Line 6: earned-income-capped qualifying expense base. -/
def f2441EarnedIncomeBase (qpCount expenses excludedBenefits tpEarned spEarned : Int)
    (isMfj isMfsDisallowed : Bool) : Int :=
  if isMfsDisallowed then 0
  else
    let l3 := f2441AllowableExpenses qpCount expenses excludedBenefits
    let l4 := max 0 tpEarned
    let l5 := if isMfj then max 0 spEarned else l4
    min l3 (min l4 l5)

/-- Form 2441 Line 8: TY2026 two-tier credit percentage (`50%` down to `20%`),
    matching `crates/t4a-fed-2026/phase2-params.toml`. -/
def f2441RatePct (agi : Int) (isMfj : Bool) : Int :=
  if agi ≤ 1500000 then 50
  else if agi ≤ 4300000 then 50 - ((agi - 1500001) / 200000 + 1)
  else if isMfj then
    if agi ≤ 15000000 then 35
    else max 20 (35 - ((agi - 15000001) / 400000 + 1))
  else
    if agi ≤ 7500000 then 35
    else max 20 (35 - ((agi - 7500001) / 200000 + 1))

/-- Form 2441 Line 9a: tentative credit rounded to whole dollars. -/
def f2441TentativeCredit (base agi : Int) (isMfj : Bool) : Int :=
  divRoundHalfAway (max 0 base * f2441RatePct agi isMfj) 10000 * 100

/-- Form 2441 Line 11: child and dependent care credit capped at liability limit. -/
def f2441Credit (qpCount expenses excludedBenefits tpEarned spEarned agi taxLimit : Int)
    (isMfj isMfsDisallowed : Bool) : Int :=
  min (f2441TentativeCredit
    (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed)
    agi isMfj) (max 0 taxLimit)

/-- Form 2441 Line 8 credit rate is always bounded in `[20%, 50%]`. -/
theorem f2441RatePct_bounds (agi : Int) (isMfj : Bool) :
    20 ≤ f2441RatePct agi isMfj ∧ f2441RatePct agi isMfj ≤ 50 := by
  unfold f2441RatePct
  cases isMfj <;> repeat (first | split | omega)

/-- Form 2441 Line 8 credit rate is non-increasing in AGI. -/
theorem f2441RatePct_anti_mono_agi (agi₁ agi₂ : Int) (isMfj : Bool) (hle : agi₁ ≤ agi₂) :
    f2441RatePct agi₂ isMfj ≤ f2441RatePct agi₁ isMfj := by
  unfold f2441RatePct
  cases isMfj <;> simp only [Bool.false_eq_true, ↓reduceIte] <;>
    repeat (first | split | omega)

/-- Form 2441 Line 6 base is bounded by taxpayer/spouse earned income and statutory expense limit. -/
theorem f2441EarnedIncomeBase_bounds (qpCount expenses excludedBenefits tpEarned spEarned : Int)
    (isMfj isMfsDisallowed : Bool) :
    let b := f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed
    0 ≤ b ∧ b ≤ max 0 tpEarned ∧ (isMfj = true → b ≤ max 0 spEarned) ∧
    b ≤ f2441ExpenseLimit qpCount ∧ b ≤ 600000 := by
  unfold f2441EarnedIncomeBase f2441AllowableExpenses f2441ExpenseLimit
  cases isMfsDisallowed <;> cases isMfj <;>
    simp only [Bool.false_eq_true, ↓reduceIte, true_implies, false_implies, true_and] <;>
    repeat (first | split | omega)

/-- Form 2441 Line 11 credit is bounded in `[0, min($3,000, taxLimit)]`. -/
theorem f2441Credit_bounds (qpCount expenses excludedBenefits tpEarned spEarned agi taxLimit : Int)
    (isMfj isMfsDisallowed : Bool) :
    let c := f2441Credit qpCount expenses excludedBenefits tpEarned spEarned agi taxLimit isMfj isMfsDisallowed
    0 ≤ c ∧ c ≤ 300000 ∧ c ≤ max 0 taxLimit := by
  have hb := f2441EarnedIncomeBase_bounds qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed
  have hr := f2441RatePct_bounds agi isMfj
  have htent_nn : 0 ≤ f2441TentativeCredit
      (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed)
      agi isMfj := by
    unfold f2441TentativeCredit
    have hnn := divRoundHalfAway_nonneg_mul
      (a := max 0 (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed))
      (b := f2441RatePct agi isMfj) (d := 10000) (by omega) (by omega) (by omega)
    omega
  have htent_le : f2441TentativeCredit
      (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed)
      agi isMfj ≤ 300000 := by
    unfold f2441TentativeCredit
    have hmul : max 0 (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed) *
        f2441RatePct agi isMfj ≤ 30000000 := by
      have h1 : max 0 (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed) *
          f2441RatePct agi isMfj ≤ 600000 * 50 := by
        calc max 0 (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed) *
              f2441RatePct agi isMfj
            ≤ max 0 (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed) * 50 :=
              Int.mul_le_mul_of_nonneg_left hr.2 (by omega)
          _ ≤ 600000 * 50 := Int.mul_le_mul_of_nonneg_right (by omega) (by omega)
      omega
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (10000 : Int))
    have h3k : divRoundHalfAway 30000000 10000 = 3000 := by decide
    omega
  unfold f2441Credit
  omega

/-- Form 2441 Line 11 credit is non-increasing in AGI (holding earned income and tax limit fixed). -/
theorem f2441Credit_anti_mono_agi (qpCount expenses excludedBenefits tpEarned spEarned agi₁ agi₂ taxLimit : Int)
    (isMfj isMfsDisallowed : Bool) (hle : agi₁ ≤ agi₂) :
    f2441Credit qpCount expenses excludedBenefits tpEarned spEarned agi₂ taxLimit isMfj isMfsDisallowed ≤
    f2441Credit qpCount expenses excludedBenefits tpEarned spEarned agi₁ taxLimit isMfj isMfsDisallowed := by
  have hr := f2441RatePct_anti_mono_agi agi₁ agi₂ isMfj hle
  have htent : f2441TentativeCredit
      (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed)
      agi₂ isMfj ≤
      f2441TentativeCredit
      (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed)
      agi₁ isMfj := by
    unfold f2441TentativeCredit
    have hmul := Int.mul_le_mul_of_nonneg_left hr (by omega : 0 ≤ max 0
      (f2441EarnedIncomeBase qpCount expenses excludedBenefits tpEarned spEarned isMfj isMfsDisallowed))
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (10000 : Int))
    omega
  unfold f2441Credit
  omega

/-! ### Form 8863 — Education Credits (AOTC & LLC)

Primary sources: `congress.usc26.2026 § 25A`; `congress.pl119-21.2025 § 70606` p. 219;
`irs.dft.f8863.2026` pp. 1–3; `irs.dft.i8863.2026` pp. 1–10. -/

/-- Form 8863 Part III Line 30: tentative per-student AOTC
    (`100%` of first `$2,000` + `25%` of next `$2,000`, max `$2,500`). -/
def f8863AotcStudentTentative (aqee : Int) : Int :=
  let l27 := min (max 0 aqee) 400000
  let l28 := max 0 (l27 - 200000)
  let l29 := divRoundHalfAway (l28 * 25) 10000 * 100
  if l28 = 0 then l27 else 200000 + l29

/-- Form 8863 Lines 6 & 17: MAGI phase-out decimal scaled by `10^3` (`[0, 1000]`). -/
def f8863PhaseoutRatio (magi ceiling range : Int) : Int :=
  let head := max 0 (ceiling - magi)
  if head ≤ 0 ∨ range ≤ 0 then 0
  else if range ≤ head then 1000
  else min 1000 (max 0 (divRoundHalfAway (head * 1000) range))

/-- Form 8863 Line 7: allowable AOTC after MAGI phase-out. -/
def f8863AotcAllowable (tentative magi ceiling range : Int) : Int :=
  divRoundHalfAway (max 0 tentative * f8863PhaseoutRatio magi ceiling range) 100000 * 100

/-- Form 8863 Line 8: refundable AOTC (`40%` of Line 7, or `0` when under-24 restricted). -/
def f8863AotcRefundable (allowable : Int) (under24Restricted : Bool) : Int :=
  if under24Restricted then 0
  else divRoundHalfAway (max 0 allowable * 40) 10000 * 100

/-- Form 8863 Line 9: nonrefundable AOTC (`Line 7 - Line 8`). -/
def f8863AotcNonrefundable (allowable : Int) (under24Restricted : Bool) : Int :=
  max 0 (max 0 allowable - f8863AotcRefundable allowable under24Restricted)

/-- Form 8863 Line 12: tentative Lifetime Learning Credit (`20%` of `min(expenses, $10,000)`). -/
def f8863LlcTentative (expenses : Int) : Int :=
  divRoundHalfAway (min (max 0 expenses) 1000000 * 20) 10000 * 100

/-- Form 8863 Line 18: allowable Lifetime Learning Credit after MAGI phase-out. -/
def f8863LlcAllowable (expenses magi ceiling range : Int) : Int :=
  divRoundHalfAway (f8863LlcTentative expenses * f8863PhaseoutRatio magi ceiling range) 100000 * 100

/-- Per-student tentative AOTC is bounded in `[0, $2,500]`. -/
theorem f8863AotcStudentTentative_bounds (aqee : Int) :
    let t := f8863AotcStudentTentative aqee
    0 ≤ t ∧ t ≤ 250000 := by
  unfold f8863AotcStudentTentative
  dsimp only
  split
  · omega
  · have hnn := divRoundHalfAway_nonneg_mul
      (by omega : 0 ≤ max 0 (min (max 0 aqee) 400000 - 200000))
      (by omega : 0 ≤ (25 : Int)) (by omega : 0 < (10000 : Int))
    have hmul : max 0 (min (max 0 aqee) 400000 - 200000) * 25 ≤ 5000000 := by omega
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (10000 : Int))
    have h500 : divRoundHalfAway 5000000 10000 = 500 := by decide
    omega

/-- Form 8863 phase-out ratio is bounded in `[0, 1000]`. -/
theorem f8863PhaseoutRatio_bounds (magi ceiling range : Int) :
    let r := f8863PhaseoutRatio magi ceiling range
    0 ≤ r ∧ r ≤ 1000 := by
  unfold f8863PhaseoutRatio
  dsimp only
  split
  · omega
  · split <;> omega

/-- Form 8863 phase-out ratio is non-increasing in MAGI. -/
theorem f8863PhaseoutRatio_anti_mono_magi (magi₁ magi₂ ceiling range : Int)
    (hle : magi₁ ≤ magi₂) :
    f8863PhaseoutRatio magi₂ ceiling range ≤ f8863PhaseoutRatio magi₁ ceiling range := by
  unfold f8863PhaseoutRatio
  dsimp only
  by_cases hr : range ≤ 0
  · simp [hr]
  · by_cases h2 : max 0 (ceiling - magi₂) ≤ 0
    · simp only [h2, hr, or_false, ↓reduceIte]
      split
      · omega
      · split <;> omega
    · have h1 : ¬ (max 0 (ceiling - magi₁) ≤ 0) := by omega
      simp only [h1, h2, hr, or_self, ↓reduceIte]
      by_cases hf1 : range ≤ max 0 (ceiling - magi₁)
      · simp only [hf1, ↓reduceIte]
        split <;> omega
      · have hf2 : ¬ (range ≤ max 0 (ceiling - magi₂)) := by omega
        simp only [hf1, hf2, ↓reduceIte]
        have hm : divRoundHalfAway (max 0 (ceiling - magi₂) * 1000) range ≤
            divRoundHalfAway (max 0 (ceiling - magi₁) * 1000) range := by
          apply divRoundHalfAway_mono _ (by omega : 0 < range)
          omega
        omega

/-- Form 8863 AOTC allowable credit and refundable/nonrefundable split satisfy exact bounds
    and conservation for whole-dollar tentative credits. -/
theorem f8863Aotc_bounds_and_split (tentative magi ceiling range : Int)
    (under24Restricted : Bool) (ht : 0 ≤ tentative) (hwhole : tentative % 100 = 0) :
    let l7 := f8863AotcAllowable tentative magi ceiling range
    let l8 := f8863AotcRefundable l7 under24Restricted
    let l9 := f8863AotcNonrefundable l7 under24Restricted
    0 ≤ l7 ∧ l7 ≤ tentative ∧ 0 ≤ l8 ∧ l8 ≤ l7 ∧ l8 + l9 = l7 := by
  have hr := f8863PhaseoutRatio_bounds magi ceiling range
  have hl7_nn : 0 ≤ f8863AotcAllowable tentative magi ceiling range := by
    unfold f8863AotcAllowable
    have hnn := divRoundHalfAway_nonneg_mul (by omega : 0 ≤ max 0 tentative) hr.1 (by omega : 0 < (100000 : Int))
    omega
  have hl7_le : f8863AotcAllowable tentative magi ceiling range ≤ tentative := by
    unfold f8863AotcAllowable
    have ht_eq : max 0 tentative = tentative := by omega
    rw [ht_eq]
    exact divRoundHalfAway_scale_bound tentative (f8863PhaseoutRatio magi ceiling range) 1000
      ht hwhole hr.2 (by omega)
  have hl7_whole : f8863AotcAllowable tentative magi ceiling range % 100 = 0 := by
    unfold f8863AotcAllowable
    omega
  have hl8_bounds : 0 ≤ f8863AotcRefundable (f8863AotcAllowable tentative magi ceiling range) under24Restricted ∧
      f8863AotcRefundable (f8863AotcAllowable tentative magi ceiling range) under24Restricted ≤
      f8863AotcAllowable tentative magi ceiling range := by
    unfold f8863AotcRefundable
    cases under24Restricted
    · simp only [Bool.false_eq_true, ↓reduceIte]
      have heq : max 0 (f8863AotcAllowable tentative magi ceiling range) =
          f8863AotcAllowable tentative magi ceiling range := by omega
      have hnn := divRoundHalfAway_nonneg_mul hl7_nn
        (by omega : 0 ≤ (40 : Int)) (by omega : 0 < (10000 : Int))
      have hle : divRoundHalfAway (f8863AotcAllowable tentative magi ceiling range * 40) 10000 * 100 ≤
          f8863AotcAllowable tentative magi ceiling range := by
        simpa using divRoundHalfAway_scale_bound (f8863AotcAllowable tentative magi ceiling range) 40 100
          hl7_nn hl7_whole (by omega) (by omega)
      rw [heq]
      omega
    · simp only [↓reduceIte]
      omega
  unfold f8863AotcNonrefundable
  dsimp only
  omega

/-- Form 8863 allowable AOTC and refundable AOTC are non-increasing in MAGI. -/
theorem f8863Aotc_anti_mono_magi (tentative magi₁ magi₂ ceiling range : Int)
    (under24Restricted : Bool) (hle : magi₁ ≤ magi₂) :
    let l7_1 := f8863AotcAllowable tentative magi₁ ceiling range
    let l7_2 := f8863AotcAllowable tentative magi₂ ceiling range
    l7_2 ≤ l7_1 ∧ f8863AotcRefundable l7_2 under24Restricted ≤ f8863AotcRefundable l7_1 under24Restricted := by
  have hr := f8863PhaseoutRatio_anti_mono_magi magi₁ magi₂ ceiling range hle
  have hl7 : f8863AotcAllowable tentative magi₂ ceiling range ≤
      f8863AotcAllowable tentative magi₁ ceiling range := by
    unfold f8863AotcAllowable
    have hmul := Int.mul_le_mul_of_nonneg_left hr (by omega : 0 ≤ max 0 tentative)
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (100000 : Int))
    omega
  refine ⟨hl7, ?_⟩
  unfold f8863AotcRefundable
  cases under24Restricted
  · simp only [Bool.false_eq_true, ↓reduceIte]
    have hmul : max 0 (f8863AotcAllowable tentative magi₂ ceiling range) * 40 ≤
        max 0 (f8863AotcAllowable tentative magi₁ ceiling range) * 40 := by omega
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (10000 : Int))
    omega
  · simp only [↓reduceIte]
    omega

/-- Form 8863 allowable Lifetime Learning Credit is bounded in `[0, $2,000]`. -/
theorem f8863Llc_bounds (expenses magi ceiling range : Int) :
    let l18 := f8863LlcAllowable expenses magi ceiling range
    0 ≤ l18 ∧ l18 ≤ 200000 := by
  have htent_bounds : 0 ≤ f8863LlcTentative expenses ∧ f8863LlcTentative expenses ≤ 200000 := by
    unfold f8863LlcTentative
    have hnn := divRoundHalfAway_nonneg_mul
      (by omega : 0 ≤ min (max 0 expenses) 1000000) (by omega : 0 ≤ (20 : Int)) (by omega : 0 < (10000 : Int))
    have hmul : min (max 0 expenses) 1000000 * 20 ≤ 20000000 := by omega
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (10000 : Int))
    have h2k : divRoundHalfAway 20000000 10000 = 2000 := by decide
    omega
  have htent_whole : f8863LlcTentative expenses % 100 = 0 := by
    unfold f8863LlcTentative
    omega
  have hr := f8863PhaseoutRatio_bounds magi ceiling range
  unfold f8863LlcAllowable
  dsimp only
  constructor
  · have hnn := divRoundHalfAway_nonneg_mul htent_bounds.1 hr.1 (by omega : 0 < (100000 : Int))
    omega
  · have hle : divRoundHalfAway (f8863LlcTentative expenses *
        f8863PhaseoutRatio magi ceiling range) 100000 * 100 ≤ f8863LlcTentative expenses := by
      simpa using divRoundHalfAway_scale_bound (f8863LlcTentative expenses)
        (f8863PhaseoutRatio magi ceiling range) 1000 htent_bounds.1 htent_whole hr.2 (by omega)
    omega

/-- Form 8863 allowable Lifetime Learning Credit is non-increasing in MAGI. -/
theorem f8863Llc_anti_mono_magi (expenses magi₁ magi₂ ceiling range : Int) (hle : magi₁ ≤ magi₂) :
    f8863LlcAllowable expenses magi₂ ceiling range ≤ f8863LlcAllowable expenses magi₁ ceiling range := by
  have hr := f8863PhaseoutRatio_anti_mono_magi magi₁ magi₂ ceiling range hle
  have htent_nn : 0 ≤ f8863LlcTentative expenses := by
    unfold f8863LlcTentative
    have hnn := divRoundHalfAway_nonneg_mul
      (by omega : 0 ≤ min (max 0 expenses) 1000000) (by omega : 0 ≤ (20 : Int)) (by omega : 0 < (10000 : Int))
    omega
  unfold f8863LlcAllowable
  have hmul := Int.mul_le_mul_of_nonneg_left hr htent_nn
  have hm := divRoundHalfAway_mono hmul (by omega : 0 < (100000 : Int))
  omega

/-! ### Form 8615 — Kiddie Tax Non-Negativity & Threshold Immunity

Primary sources: `congress.usc26.2026 § 1(g)`; `irs.rp-25-32.2025 § 4.02` p. 12;
`irs.dft.f8615.2026` pp. 1–2; `irs.dft.i8615.2026` pp. 1–7. -/

/-- Form 8615 Line 5: net unearned income (`min(max(0, unearned - threshold), childTaxable)`). -/
def f8615NetUnearned (unearned threshold childTaxable : Int) : Int :=
  min (max 0 (max 0 unearned - max 0 threshold)) (max 0 childTaxable)

/-- Form 8615 Line 18: child's final tax under parent-rate stacking with optional sibling proration. -/
def f8615Tax (parentTaxFn childTaxFn : Int → Int)
    (unearned threshold childTaxable parentTaxable siblingNetUnearned : Int) : Int :=
  let l5 := f8615NetUnearned unearned threshold childTaxable
  let l4 := max 0 childTaxable
  let l17 := childTaxFn l4
  if l5 ≤ 0 then l17
  else
    let l6 := max 0 parentTaxable
    let l7 := max 0 siblingNetUnearned
    let l9 := parentTaxFn (l5 + l6 + l7)
    let l10 := parentTaxFn l6
    let l11 := max 0 (l9 - l10)
    let l13 :=
      if l7 ≤ 0 then l11
      else
        let ratio := min 10000 (max 0 (divRoundHalfAway (l5 * 10000) (l5 + l7)))
        divRoundHalfAway (l11 * ratio) 1000000 * 100
    let l14 := max 0 (l4 - l5)
    let l15 := childTaxFn l14
    max (l13 + l15) l17

/-- Form 8615 Line 5 net unearned income is bounded in `[0, max 0 childTaxable]`. -/
theorem f8615NetUnearned_bounds (unearned threshold childTaxable : Int) :
    let l5 := f8615NetUnearned unearned threshold childTaxable
    0 ≤ l5 ∧ l5 ≤ max 0 childTaxable := by
  unfold f8615NetUnearned
  omega

/-- When unearned income is at or below `threshold`, Form 8615 Line 5 is zero. -/
theorem f8615NetUnearned_zero_below_threshold (unearned threshold childTaxable : Int)
    (hthr : 0 ≤ threshold) (hle : unearned ≤ threshold) :
    f8615NetUnearned unearned threshold childTaxable = 0 := by
  unfold f8615NetUnearned
  omega

/-- Form 8615 final tax is never less than the child's regular tax on total taxable income. -/
theorem f8615Tax_ge_child_regular (parentTaxFn childTaxFn : Int → Int)
    (unearned threshold childTaxable parentTaxable siblingNetUnearned : Int) :
    childTaxFn (max 0 childTaxable) ≤
    f8615Tax parentTaxFn childTaxFn unearned threshold childTaxable parentTaxable siblingNetUnearned := by
  unfold f8615Tax
  dsimp only
  split <;> omega

/-- Form 8615 final tax is always non-negative when `childTaxFn` is non-negative on non-negative inputs. -/
theorem f8615Tax_nonneg (parentTaxFn childTaxFn : Int → Int)
    (hchild : ∀ x, 0 ≤ x → 0 ≤ childTaxFn x)
    (unearned threshold childTaxable parentTaxable siblingNetUnearned : Int) :
    0 ≤ f8615Tax parentTaxFn childTaxFn unearned threshold childTaxable parentTaxable siblingNetUnearned := by
  have h1 := hchild (max 0 childTaxable) (by omega)
  have h2 := f8615Tax_ge_child_regular parentTaxFn childTaxFn unearned threshold childTaxable parentTaxable siblingNetUnearned
  omega

/-- Threshold immunity: when child unearned income does not exceed `threshold`, Form 8615 tax
    equals the child's ordinary regular tax regardless of parent income or sibling income. -/
theorem f8615Tax_threshold_immunity (parentTaxFn childTaxFn : Int → Int)
    (unearned threshold childTaxable parentTaxable siblingNetUnearned : Int)
    (hthr : 0 ≤ threshold) (hle : unearned ≤ threshold) :
    f8615Tax parentTaxFn childTaxFn unearned threshold childTaxable parentTaxable siblingNetUnearned =
    childTaxFn (max 0 childTaxable) := by
  unfold f8615Tax
  dsimp only
  rw [f8615NetUnearned_zero_below_threshold unearned threshold childTaxable hthr hle]
  simp

/-! ### Form 2210 — Underpayment Penalty Safe-Harbor Exemptions

Primary sources: `congress.usc26.2026 § 6654(d)(1), (e)(1)–(2)`;
`irs.dft.f2210.2026` pp. 1–4; `irs.i2210.2025` pp. 1–3;
`irs.f1040es.2026` pp. 4–5; `irs.p505.2026` p. 25. -/

/-- Form 2210 Line 5: `90%` of current-year tax rounded to whole dollars. -/
def f2210CurrentYear90 (l4 : Int) : Int :=
  divRoundHalfAway (max 0 l4 * 90) 10000 * 100

/-- Form 2210 Line 8: prior-year safe harbor (`100%`, or `110%` if prior AGI exceeds
    `$150,000` / `$75,000` MFS; `0` if no full 12-month prior-year return). -/
def f2210PriorYearSafeHarbor (priorTax priorAgi : Int) (isMfs hasPrior12Mo : Bool) : Int :=
  if !hasPrior12Mo then 0
  else
    let thr := if isMfs then 7500000 else 15000000
    let pct := if priorAgi > thr then 110 else 100
    divRoundHalfAway (max 0 priorTax * pct) 10000 * 100

/-- Form 2210 Line 9: required annual payment (`Line 5` if no prior 12-month return,
    else `min(Line 5, Line 8)`). -/
def f2210RequiredAnnualPayment (l4 priorTax priorAgi : Int) (isMfs hasPrior12Mo : Bool) : Int :=
  let l5 := f2210CurrentYear90 l4
  if !hasPrior12Mo then l5
  else min l5 (f2210PriorYearSafeHarbor priorTax priorAgi isMfs true)

/-- Form 2210 Part I safe-harbor exemption: true when `$1,000` de minimis applies (`l4 < $1,000`
    or `l7 < $1,000`), Exception 1 (`priorZeroTax`), or withholding meets Line 9. -/
def f2210SafeHarborExempt (l4 withholding priorTax priorAgi : Int)
    (isMfs hasPrior12Mo priorZeroTax : Bool) : Bool :=
  let l4nn := max 0 l4
  let l7 := max 0 (l4nn - max 0 withholding)
  let l9 := f2210RequiredAnnualPayment l4nn priorTax priorAgi isMfs hasPrior12Mo
  l4nn < 100000 || l7 < 100000 || priorZeroTax || max 0 withholding ≥ l9

/-- Form 2210 Line 9 required annual payment is non-negative and bounded by both safe harbors. -/
theorem f2210RequiredAnnualPayment_bounds (l4 priorTax priorAgi : Int) (isMfs hasPrior12Mo : Bool) :
    let l9 := f2210RequiredAnnualPayment l4 priorTax priorAgi isMfs hasPrior12Mo
    0 ≤ l9 ∧ l9 ≤ f2210CurrentYear90 l4 ∧
    (hasPrior12Mo = true → l9 ≤ f2210PriorYearSafeHarbor priorTax priorAgi isMfs true) := by
  have h5_nn : 0 ≤ f2210CurrentYear90 l4 := by
    unfold f2210CurrentYear90
    have hnn := divRoundHalfAway_nonneg_mul (by omega : 0 ≤ max 0 l4) (by omega : 0 ≤ (90 : Int)) (by omega : 0 < (10000 : Int))
    omega
  have h8_nn : 0 ≤ f2210PriorYearSafeHarbor priorTax priorAgi isMfs true := by
    unfold f2210PriorYearSafeHarbor
    dsimp only
    simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
    have hpct : 0 ≤ (if priorAgi > (if isMfs then 7500000 else 15000000) then (110 : Int) else 100) := by
      split <;> omega
    have hnn := divRoundHalfAway_nonneg_mul (by omega : 0 ≤ max 0 priorTax) hpct (by omega : 0 < (10000 : Int))
    omega
  unfold f2210RequiredAnnualPayment
  cases hasPrior12Mo
  · simp only [Bool.not_false, ↓reduceIte, Bool.false_eq_true, false_implies, and_true]
    exact ⟨h5_nn, by omega⟩
  · simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte, true_implies]
    omega

/-- `$1,000` de minimis exemption: tax under `$1,000` or net balance after withholding under `$1,000`
    always exempts the taxpayer from Form 2210 penalty. -/
theorem f2210SafeHarbor_de_minimis (l4 withholding priorTax priorAgi : Int)
    (isMfs hasPrior12Mo priorZeroTax : Bool)
    (hdm : max 0 l4 < 100000 ∨ max 0 (max 0 l4 - max 0 withholding) < 100000) :
    f2210SafeHarborExempt l4 withholding priorTax priorAgi isMfs hasPrior12Mo priorZeroTax = true := by
  unfold f2210SafeHarborExempt
  dsimp only
  rcases hdm with h1 | h2
  · simp [h1]
  · simp [h2]

/-- Withholding covering at least `90%` of current-year tax always exempts the taxpayer. -/
theorem f2210SafeHarbor_current_90_pct (l4 withholding priorTax priorAgi : Int)
    (isMfs hasPrior12Mo priorZeroTax : Bool)
    (h90 : f2210CurrentYear90 (max 0 l4) ≤ max 0 withholding) :
    f2210SafeHarborExempt l4 withholding priorTax priorAgi isMfs hasPrior12Mo priorZeroTax = true := by
  have hb := f2210RequiredAnnualPayment_bounds (max 0 l4) priorTax priorAgi isMfs hasPrior12Mo
  unfold f2210SafeHarborExempt
  dsimp only
  have hge : max 0 withholding ≥ f2210RequiredAnnualPayment (max 0 l4) priorTax priorAgi isMfs hasPrior12Mo := by
    omega
  simp [hge]

/-- With a full 12-month prior return, withholding covering the `100%`/`110%` prior-year safe harbor
    always exempts the taxpayer. -/
theorem f2210SafeHarbor_prior_100_110_pct (l4 withholding priorTax priorAgi : Int)
    (isMfs priorZeroTax : Bool)
    (hprior : f2210PriorYearSafeHarbor priorTax priorAgi isMfs true ≤ max 0 withholding) :
    f2210SafeHarborExempt l4 withholding priorTax priorAgi isMfs true priorZeroTax = true := by
  have hb := f2210RequiredAnnualPayment_bounds (max 0 l4) priorTax priorAgi isMfs true
  unfold f2210SafeHarborExempt
  dsimp only
  have hge : max 0 withholding ≥ f2210RequiredAnnualPayment (max 0 l4) priorTax priorAgi isMfs true := by
    have h := hb.2.2 rfl
    omega
  simp [hge]

/-- Exception 1: zero prior-year tax liability always exempts the taxpayer. -/
theorem f2210SafeHarbor_prior_zero_tax (l4 withholding priorTax priorAgi : Int)
    (isMfs hasPrior12Mo : Bool) :
    f2210SafeHarborExempt l4 withholding priorTax priorAgi isMfs hasPrior12Mo true = true := by
  unfold f2210SafeHarborExempt
  simp

/-- Prior-year safe harbor switches cleanly between `100%` and `110%` at `$150,000` (`$75,000` MFS). -/
theorem f2210PriorYearSafeHarbor_100_110_threshold (priorTax priorAgi : Int) (isMfs : Bool)
    (hp : 0 ≤ priorTax) (hwhole : priorTax % 100 = 0) :
    let thr := if isMfs then 7500000 else 15000000
    (priorAgi ≤ thr → f2210PriorYearSafeHarbor priorTax priorAgi isMfs true = priorTax) ∧
    (thr < priorAgi → f2210PriorYearSafeHarbor priorTax priorAgi isMfs true =
      divRoundHalfAway (priorTax * 110) 10000 * 100) := by
  dsimp only
  unfold f2210PriorYearSafeHarbor
  dsimp only
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  have hp_eq : max 0 priorTax = priorTax := by omega
  rw [hp_eq]
  constructor
  · intro hle
    have hnot : ¬ (priorAgi > if isMfs then 7500000 else 15000000) := by omega
    simp only [hnot, ↓reduceIte]
    have hk : priorTax = (priorTax / 100) * 100 := by omega
    have heq : priorTax * 100 = (priorTax / 100) * 10000 := by omega
    rw [heq, divRoundHalfAway_mul_cancel (priorTax / 100) 10000 (by omega)]
    omega
  · intro hgt
    have hg : priorAgi > if isMfs then 7500000 else 15000000 := by omega
    simp [hg]

end T4A.Spec
