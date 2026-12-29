import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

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

private theorem divRoundHalfAway_mul_10000_le_roundDollars (x r : Int)
    (hx : 0 ≤ x) (hr : r ≤ 10000) :
    divRoundHalfAway (x * r) 1000000 * 100 ≤ roundDollars x := by
  have hmul : x * r ≤ x * 10000 := Int.mul_le_mul_of_nonneg_left hr hx
  have hm := divRoundHalfAway_mono hmul (by omega : 0 < (1000000 : Int))
  have heq : divRoundHalfAway (x * 10000) 1000000 = divRoundHalfAway x 100 := by
    have hb1 := divRoundHalfAway_exact_nonneg (n := x * 10000) (d := 1000000) (by omega) (by omega)
    have hb2 := divRoundHalfAway_exact_nonneg (n := x) (d := 100) hx (by omega)
    omega
  unfold roundDollars
  omega

/-! ### Form 1116 — Foreign Tax Credit Limitation

Primary sources: `congress.usc26.2026 §§ 904(a), 904(d), 904(j)`;
`irs.dft.f1116.2026` Lines 14, 17–24; `irs.dft.i1116.2026` pp. 2–5, 19–24. -/

/-- Form 1116 Line 19: foreign-to-worldwide taxable income ratio scaled by `scale`
    (`10^4` in `crates/t4a-fed-2026/src/rules/f1116.rs`), clamped to `[0, scale]`. -/
def f1116RatioScaled (foreignTi worldwideTi scale : Int) : Int :=
  if foreignTi ≤ 0 ∨ worldwideTi ≤ 0 ∨ scale ≤ 0 then 0
  else min scale (max 0 (divRoundHalfAway (foreignTi * scale) worldwideTi))

/-- Form 1116 Line 21: maximum foreign tax credit limitation
    `round_dollars(usTax * min(1, round_scale(foreignTi / worldwideTi)))`. -/
def f1116Limit (foreignTi worldwideTi usTax scale : Int) : Int :=
  let ft := max 0 foreignTi
  let wt := max 0 worldwideTi
  let tax := max 0 usTax
  if ft = 0 ∨ wt = 0 ∨ tax = 0 ∨ scale ≤ 0 then 0
  else divRoundHalfAway (tax * f1116RatioScaled ft wt scale) (scale * 100) * 100

/-- Form 1116 Line 24: foreign tax credit for a single basket,
    `min(max(0, foreignTax), f1116Limit foreignTi worldwideTi usTax scale)`. -/
def f1116Credit (foreignTax foreignTi worldwideTi usTax scale : Int) : Int :=
  min (max 0 foreignTax) (f1116Limit foreignTi worldwideTi usTax scale)

/-- Form 1116 Line 19 scaled ratio is bounded in `[0, scale]`. -/
theorem f1116RatioScaled_bounds (foreignTi worldwideTi scale : Int) (hscale : 0 ≤ scale) :
    let r := f1116RatioScaled foreignTi worldwideTi scale
    0 ≤ r ∧ r ≤ scale := by
  unfold f1116RatioScaled
  dsimp only
  split <;> omega

/-- Form 1116 Line 21 limitation is bounded in `[0, usTax]` for whole-dollar non-negative U.S. tax. -/
theorem f1116Limit_bounds (foreignTi worldwideTi usTax scale : Int)
    (htax : 0 ≤ usTax) (hwhole : usTax % 100 = 0) (hscale : 0 < scale) :
    let lim := f1116Limit foreignTi worldwideTi usTax scale
    0 ≤ lim ∧ lim ≤ usTax := by
  unfold f1116Limit
  dsimp only
  split
  · omega
  · have htax_eq : max 0 usTax = usTax := by omega
    have hr := f1116RatioScaled_bounds (max 0 foreignTi) (max 0 worldwideTi) scale (by omega)
    rw [htax_eq]
    constructor
    · have hnn := divRoundHalfAway_nonneg_mul htax hr.1 (by omega : 0 < scale * 100)
      omega
    · exact divRoundHalfAway_scale_bound usTax
        (f1116RatioScaled (max 0 foreignTi) (max 0 worldwideTi) scale) scale htax hwhole hr.2 hscale

/-- Form 1116 Line 24 credit satisfies `0 ≤ credit ≤ min(foreignTax, limit)` and `credit ≤ usTax`. -/
theorem f1116Credit_bounds (foreignTax foreignTi worldwideTi usTax scale : Int)
    (hft : 0 ≤ foreignTax) (htax : 0 ≤ usTax) (hwhole : usTax % 100 = 0) (hscale : 0 < scale) :
    let c := f1116Credit foreignTax foreignTi worldwideTi usTax scale
    let lim := f1116Limit foreignTi worldwideTi usTax scale
    0 ≤ c ∧ c ≤ min foreignTax lim ∧ c ≤ usTax := by
  have hb := f1116Limit_bounds foreignTi worldwideTi usTax scale htax hwhole hscale
  unfold f1116Credit
  dsimp only
  omega

/-- With non-positive foreign-source taxable income, Form 1116 credit is zero. -/
theorem f1116Credit_zero_when_no_foreign_income (foreignTax foreignTi worldwideTi usTax scale : Int)
    (hno : foreignTi ≤ 0) :
    f1116Credit foreignTax foreignTi worldwideTi usTax scale = 0 := by
  unfold f1116Credit f1116Limit
  dsimp only
  have hft : max 0 foreignTi = 0 := by omega
  simp only [hft, true_or, ↓reduceIte]
  omega

/-- Form 1116 credit is non-decreasing in creditable foreign taxes paid. -/
theorem f1116Credit_mono_foreign_tax (ft₁ ft₂ foreignTi worldwideTi usTax scale : Int)
    (hle : ft₁ ≤ ft₂) :
    f1116Credit ft₁ foreignTi worldwideTi usTax scale ≤
    f1116Credit ft₂ foreignTi worldwideTi usTax scale := by
  unfold f1116Credit
  omega

/-! ### Form 2555 — FEIE Daily Proration & Housing Exclusion Cap

Primary sources: `congress.usc26.2026 § 911`; `irs.rp-25-32.2025 § 4.39` p. 25;
`irs.dft.f2555.2026` pp. 2–4 (Lines 28–43); `irs.dft.i2555.2026` pp. 3–8. -/

/-- Clamps qualifying days to `[0, max 0 yearDays]`. -/
def f2555ClampDays (days yearDays : Int) : Int :=
  min (max 0 days) (max 0 yearDays)

/-- Form 2555 Line 39: proration decimal scaled by `10^4` (`days / yearDays`, clamped to `[0, 10000]`). -/
def f2555ProrationRatio (days yearDays : Int) : Int :=
  let d := f2555ClampDays days yearDays
  if d ≤ 0 ∨ yearDays ≤ 0 then 0
  else if yearDays ≤ d then 10000
  else min 10000 (max 0 (divRoundHalfAway (d * 10000) yearDays))

/-- Form 2555 Line 40: prorated maximum foreign earned income exclusion limit. -/
def f2555ProratedLimit (maxExclusion days yearDays : Int) : Int :=
  divRoundHalfAway (max 0 maxExclusion * f2555ProrationRatio days yearDays) 1000000 * 100

/-- Form 2555 Line 29b (raw cents): general housing expense limit
    (`annualLimit` for full year, else `dailyLimit * days`). -/
def f2555HousingLimitRaw (days yearDays dailyLimit annualLimit : Int) : Int :=
  let d := f2555ClampDays days yearDays
  if yearDays ≤ d ∧ 0 < yearDays then max 0 annualLimit else max 0 dailyLimit * d

/-- Form 2555 Line 32: base housing amount
    (`annualBase` for full year, else `round_dollars(dailyBase * days)`). -/
def f2555HousingBase (days yearDays dailyBase annualBase : Int) : Int :=
  let d := f2555ClampDays days yearDays
  if yearDays ≤ d ∧ 0 < yearDays then max 0 annualBase else roundDollars (max 0 dailyBase * d)

/-- Form 2555 Line 33 (raw cents): housing amount above base, capped by Line 29b limit. -/
def f2555HousingAmountRaw (housingExp days yearDays dailyLimit annualLimit dailyBase annualBase : Int) : Int :=
  let l29b := f2555HousingLimitRaw days yearDays dailyLimit annualLimit
  let l30 := min (max 0 housingExp) l29b
  let l32 := f2555HousingBase days yearDays dailyBase annualBase
  max 0 (l30 - l32)

/-- Form 2555 Line 35: employer-provided ratio scaled by `10^4`, clamped to `[0, 10000]`. -/
def f2555EmployerRatio (empProvided fei l33Raw : Int) : Int :=
  if l33Raw ≤ 0 ∨ fei ≤ 0 then 0
  else min 10000 (max 0 (divRoundHalfAway (max 0 empProvided * 10000) fei))

/-- Form 2555 Line 36: foreign housing exclusion (`min(empProvided, round_dollars(l33 * l35))`). -/
def f2555HousingExclusion (housingExp fei empProvided days yearDays dailyLimit annualLimit dailyBase annualBase : Int) : Int :=
  let l33 := f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase
  let l35 := f2555EmployerRatio empProvided fei l33
  min (max 0 empProvided) (divRoundHalfAway (l33 * l35) 1000000 * 100)

/-- Form 2555 Line 42: foreign earned income exclusion
    (`min(proratedLimit, max(0, fei - housingExcl))`). -/
def f2555Feie (fei housingExcl maxExclusion days yearDays : Int) : Int :=
  min (f2555ProratedLimit maxExclusion days yearDays) (max 0 (max 0 fei - max 0 housingExcl))

/-- Form 2555 Line 39 proration ratio is bounded in `[0, 10000]`. -/
theorem f2555ProrationRatio_bounds (days yearDays : Int) :
    let r := f2555ProrationRatio days yearDays
    0 ≤ r ∧ r ≤ 10000 := by
  unfold f2555ProrationRatio
  dsimp only
  split
  · omega
  · split <;> omega

/-- Form 2555 Line 39 proration ratio is non-decreasing in qualifying days. -/
theorem f2555ProrationRatio_mono_days (days₁ days₂ yearDays : Int) (hy : 0 < yearDays)
    (hle : days₁ ≤ days₂) :
    f2555ProrationRatio days₁ yearDays ≤ f2555ProrationRatio days₂ yearDays := by
  unfold f2555ProrationRatio f2555ClampDays
  dsimp only
  have hd : min (max 0 days₁) (max 0 yearDays) ≤ min (max 0 days₂) (max 0 yearDays) := by omega
  by_cases h1 : min (max 0 days₁) (max 0 yearDays) ≤ 0
  · have hlhs : (if min (max 0 days₁) (max 0 yearDays) ≤ 0 ∨ yearDays ≤ 0 then (0 : Int)
      else if yearDays ≤ min (max 0 days₁) (max 0 yearDays) then 10000
      else min 10000 (max 0 (divRoundHalfAway (min (max 0 days₁) (max 0 yearDays) * 10000) yearDays))) = 0 := by
      simp [h1]
    rw [hlhs]
    split
    · omega
    · split <;> omega
  · have h2 : ¬ (min (max 0 days₂) (max 0 yearDays) ≤ 0) := by omega
    have hnoty : ¬ (yearDays ≤ 0) := by omega
    simp only [h1, h2, hnoty, or_self, ↓reduceIte]
    by_cases hf2 : yearDays ≤ min (max 0 days₂) (max 0 yearDays)
    · simp only [hf2, ↓reduceIte]
      split <;> omega
    · have hf1 : ¬ (yearDays ≤ min (max 0 days₁) (max 0 yearDays)) := by omega
      simp only [hf1, hf2, ↓reduceIte]
      have hm : divRoundHalfAway (min (max 0 days₁) (max 0 yearDays) * 10000) yearDays ≤
          divRoundHalfAway (min (max 0 days₂) (max 0 yearDays) * 10000) yearDays := by
        apply divRoundHalfAway_mono _ hy
        omega
      omega

/-- Form 2555 Line 40 prorated exclusion limit is bounded in `[0, maxExclusion]`. -/
theorem f2555ProratedLimit_bounds (maxExclusion days yearDays : Int)
    (hmax : 0 ≤ maxExclusion) (hwhole : maxExclusion % 100 = 0) :
    let lim := f2555ProratedLimit maxExclusion days yearDays
    0 ≤ lim ∧ lim ≤ maxExclusion := by
  unfold f2555ProratedLimit
  dsimp only
  have hm_eq : max 0 maxExclusion = maxExclusion := by omega
  have hr := f2555ProrationRatio_bounds days yearDays
  rw [hm_eq]
  constructor
  · have hnn := divRoundHalfAway_nonneg_mul hmax hr.1 (by omega : 0 < (1000000 : Int))
    omega
  · exact divRoundHalfAway_scale_bound maxExclusion (f2555ProrationRatio days yearDays) 10000
      hmax hwhole hr.2 (by omega)

/-- For a full qualifying year (`days ≥ yearDays`), Form 2555 Line 40 equals `maxExclusion`. -/
theorem f2555ProratedLimit_full_year (maxExclusion days yearDays : Int)
    (hmax : 0 ≤ maxExclusion) (hwhole : maxExclusion % 100 = 0)
    (hy : 0 < yearDays) (hfull : yearDays ≤ days) :
    f2555ProratedLimit maxExclusion days yearDays = maxExclusion := by
  have hr : f2555ProrationRatio days yearDays = 10000 := by
    unfold f2555ProrationRatio f2555ClampDays
    dsimp only
    have hc : min (max 0 days) (max 0 yearDays) = yearDays := by omega
    rw [hc]
    have hnot : ¬ (yearDays ≤ 0) := by omega
    simp [hnot]
  unfold f2555ProratedLimit
  rw [hr]
  have hm_eq : max 0 maxExclusion = maxExclusion := by omega
  rw [hm_eq]
  have hk : maxExclusion = (maxExclusion / 100) * 100 := by omega
  have heq : maxExclusion * 10000 = (maxExclusion / 100) * 1000000 := by omega
  rw [heq, divRoundHalfAway_mul_cancel (maxExclusion / 100) 1000000 (by omega)]
  omega

/-- Form 2555 Line 40 prorated exclusion limit is non-decreasing in qualifying days. -/
theorem f2555ProratedLimit_mono_days (maxExclusion days₁ days₂ yearDays : Int)
    (hy : 0 < yearDays) (hle : days₁ ≤ days₂) :
    f2555ProratedLimit maxExclusion days₁ yearDays ≤
    f2555ProratedLimit maxExclusion days₂ yearDays := by
  unfold f2555ProratedLimit
  have hr := f2555ProrationRatio_mono_days days₁ days₂ yearDays hy hle
  have hmul : max 0 maxExclusion * f2555ProrationRatio days₁ yearDays ≤
      max 0 maxExclusion * f2555ProrationRatio days₂ yearDays :=
    Int.mul_le_mul_of_nonneg_left hr (by omega)
  have hm := divRoundHalfAway_mono hmul (by omega : 0 < (1000000 : Int))
  omega

/-- Form 2555 Line 36 housing exclusion is bounded by `[0, empProvided]` and by rounded Line 33. -/
theorem f2555HousingExclusion_bounds (housingExp fei empProvided days yearDays
    dailyLimit annualLimit dailyBase annualBase : Int) :
    let l33 := f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase
    let l36 := f2555HousingExclusion housingExp fei empProvided days yearDays dailyLimit annualLimit dailyBase annualBase
    0 ≤ l36 ∧ l36 ≤ max 0 empProvided ∧ l36 ≤ roundDollars l33 := by
  have hl33_nn : 0 ≤ f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase := by
    unfold f2555HousingAmountRaw
    dsimp only
    omega
  have hl35_bounds :
      0 ≤ f2555EmployerRatio empProvided fei (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase) ∧
      f2555EmployerRatio empProvided fei (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase) ≤ 10000 := by
    unfold f2555EmployerRatio
    split <;> omega
  have hterm_nn : 0 ≤ divRoundHalfAway
      (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase *
        f2555EmployerRatio empProvided fei (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase))
      1000000 * 100 := by
    have hnn := divRoundHalfAway_nonneg_mul hl33_nn hl35_bounds.1 (by omega : 0 < (1000000 : Int))
    omega
  have hterm_le := divRoundHalfAway_mul_10000_le_roundDollars
    (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase)
    (f2555EmployerRatio empProvided fei (f2555HousingAmountRaw housingExp days yearDays dailyLimit annualLimit dailyBase annualBase))
    hl33_nn hl35_bounds.2
  unfold f2555HousingExclusion
  dsimp only
  omega

/-- Combined Form 2555 housing exclusion and FEIE cannot exceed foreign earned income. -/
theorem f2555TotalExclusion_le_fei (fei housingExcl maxExclusion days yearDays : Int)
    (hh : 0 ≤ housingExcl) (hle : housingExcl ≤ max 0 fei) :
    housingExcl + f2555Feie fei housingExcl maxExclusion days yearDays ≤ max 0 fei := by
  unfold f2555Feie
  omega

/-! ### Form 8839 — Adoption Credit Phase-Out & Refundable Cap

Primary sources: `congress.usc26.2026 §§ 23, 137`;
`congress.pl119-21.2025 §§ 70402–70403` pp. 143–144;
`irs.rp-25-32.2025 §§ 4.04(1)–(3), 4.18` pp. 13–14, 19–20;
`irs.dft.f8839.2026` pp. 1–2; `irs.dft.i8839.2026` pp. 2–11. -/

/-- Form 8839 Line 6: per-child credit base capped at `max(0, maxCredit - priorClaimed)`. -/
def f8839ChildBase (expenses priorClaimed maxCredit : Int) : Int :=
  min (max 0 (max 0 maxCredit - max 0 priorClaimed)) (max 0 expenses)

/-- Form 8839 Line 9: MAGI phase-out decimal scaled by `10^4`, clamped to `[0, 10000]`. -/
def f8839PhaseoutRatio (magi phaseoutStart phaseoutSpan : Int) : Int :=
  let ex := max 0 (magi - phaseoutStart)
  if ex ≤ 0 ∨ phaseoutSpan ≤ 0 then 0
  else min 10000 (max 0 (divRoundHalfAway (ex * 10000) phaseoutSpan))

/-- Form 8839 Line 10: MAGI phase-out reduction rounded to whole dollars. -/
def f8839PhaseoutReduction (l6 magi phaseoutStart phaseoutSpan : Int) : Int :=
  divRoundHalfAway (max 0 l6 * f8839PhaseoutRatio magi phaseoutStart phaseoutSpan) 1000000 * 100

/-- Form 8839 Line 11a: per-child adoption credit after MAGI phase-out. -/
def f8839CreditAfterMagi (l6 magi phaseoutStart phaseoutSpan : Int) : Int :=
  max 0 (max 0 l6 - f8839PhaseoutReduction l6 magi phaseoutStart phaseoutSpan)

/-- Form 8839 Line 11b: refundable adoption credit portion capped at `refundableCap` (`$5,120` TY2026). -/
def f8839RefundablePortion (creditAfterMagi refundableCap : Int) : Int :=
  min (max 0 creditAfterMagi) (max 0 refundableCap)

/-- Form 8839 Line 14: nonrefundable adoption credit portion (`l11a - l11b`). -/
def f8839NonrefundablePortion (creditAfterMagi refundableCap : Int) : Int :=
  max 0 (max 0 creditAfterMagi - f8839RefundablePortion creditAfterMagi refundableCap)

/-- Form 8839 Line 9 phase-out ratio is bounded in `[0, 10000]`. -/
theorem f8839PhaseoutRatio_bounds (magi phaseoutStart phaseoutSpan : Int) :
    let r := f8839PhaseoutRatio magi phaseoutStart phaseoutSpan
    0 ≤ r ∧ r ≤ 10000 := by
  unfold f8839PhaseoutRatio
  dsimp only
  split <;> omega

/-- Form 8839 Line 9 phase-out ratio is non-decreasing in MAGI. -/
theorem f8839PhaseoutRatio_mono_magi (magi₁ magi₂ phaseoutStart phaseoutSpan : Int)
    (hle : magi₁ ≤ magi₂) :
    f8839PhaseoutRatio magi₁ phaseoutStart phaseoutSpan ≤
    f8839PhaseoutRatio magi₂ phaseoutStart phaseoutSpan := by
  unfold f8839PhaseoutRatio
  dsimp only
  by_cases hs : phaseoutSpan ≤ 0
  · simp [hs]
  · by_cases h1 : max 0 (magi₁ - phaseoutStart) ≤ 0
    · simp only [h1, hs, or_false, ↓reduceIte]
      split <;> omega
    · have h2 : ¬ (max 0 (magi₂ - phaseoutStart) ≤ 0) := by omega
      simp only [h1, h2, hs, or_self, ↓reduceIte]
      have hm : divRoundHalfAway (max 0 (magi₁ - phaseoutStart) * 10000) phaseoutSpan ≤
          divRoundHalfAway (max 0 (magi₂ - phaseoutStart) * 10000) phaseoutSpan := by
        apply divRoundHalfAway_mono _ (by omega : 0 < phaseoutSpan)
        omega
      omega

/-- Form 8839 Line 11a credit after MAGI phase-out is bounded in `[0, max 0 l6]`. -/
theorem f8839CreditAfterMagi_bounds (l6 magi phaseoutStart phaseoutSpan : Int) :
    let c := f8839CreditAfterMagi l6 magi phaseoutStart phaseoutSpan
    0 ≤ c ∧ c ≤ max 0 l6 := by
  have hr := f8839PhaseoutRatio_bounds magi phaseoutStart phaseoutSpan
  have hred_nn : 0 ≤ f8839PhaseoutReduction l6 magi phaseoutStart phaseoutSpan := by
    unfold f8839PhaseoutReduction
    have hnn := divRoundHalfAway_nonneg_mul (by omega : 0 ≤ max 0 l6) hr.1 (by omega : 0 < (1000000 : Int))
    omega
  unfold f8839CreditAfterMagi
  omega

/-- At or above the phase-out ceiling, Form 8839 Line 11a credit is zero. -/
theorem f8839CreditAfterMagi_zero_above_ceiling (l6 magi phaseoutStart phaseoutSpan : Int)
    (hspan : 0 < phaseoutSpan) (hl6 : 0 ≤ l6) (hwhole : l6 % 100 = 0)
    (hceil : phaseoutStart + phaseoutSpan ≤ magi) :
    f8839CreditAfterMagi l6 magi phaseoutStart phaseoutSpan = 0 := by
  have hratio : f8839PhaseoutRatio magi phaseoutStart phaseoutSpan = 10000 := by
    unfold f8839PhaseoutRatio
    dsimp only
    have hnot : ¬ (max 0 (magi - phaseoutStart) ≤ 0 ∨ phaseoutSpan ≤ 0) := by omega
    simp only [hnot, ↓reduceIte]
    have hmul : phaseoutSpan * 10000 ≤ max 0 (magi - phaseoutStart) * 10000 := by omega
    have hm := divRoundHalfAway_mono hmul hspan
    rw [Int.mul_comm phaseoutSpan 10000, divRoundHalfAway_mul_cancel 10000 phaseoutSpan hspan] at hm
    omega
  unfold f8839CreditAfterMagi f8839PhaseoutReduction
  rw [hratio]
  have hl6_eq : max 0 l6 = l6 := by omega
  rw [hl6_eq]
  have heq : l6 * 10000 = (l6 / 100) * 1000000 := by omega
  rw [heq, divRoundHalfAway_mul_cancel (l6 / 100) 1000000 (by omega)]
  omega

/-- Form 8839 Line 11a credit is non-increasing in MAGI. -/
theorem f8839CreditAfterMagi_anti_mono_magi (l6 magi₁ magi₂ phaseoutStart phaseoutSpan : Int)
    (hle : magi₁ ≤ magi₂) :
    f8839CreditAfterMagi l6 magi₂ phaseoutStart phaseoutSpan ≤
    f8839CreditAfterMagi l6 magi₁ phaseoutStart phaseoutSpan := by
  have hr := f8839PhaseoutRatio_mono_magi magi₁ magi₂ phaseoutStart phaseoutSpan hle
  have hred : f8839PhaseoutReduction l6 magi₁ phaseoutStart phaseoutSpan ≤
      f8839PhaseoutReduction l6 magi₂ phaseoutStart phaseoutSpan := by
    unfold f8839PhaseoutReduction
    have hmul : max 0 l6 * f8839PhaseoutRatio magi₁ phaseoutStart phaseoutSpan ≤
        max 0 l6 * f8839PhaseoutRatio magi₂ phaseoutStart phaseoutSpan :=
      Int.mul_le_mul_of_nonneg_left hr (by omega)
    have hm := divRoundHalfAway_mono hmul (by omega : 0 < (1000000 : Int))
    omega
  unfold f8839CreditAfterMagi
  omega

/-- Refundable and nonrefundable adoption credit portions conserve the MAGI-adjusted credit. -/
theorem f8839Refundable_split_conservation (creditAfterMagi refundableCap : Int)
    (hc : 0 ≤ creditAfterMagi) (hcap : 0 ≤ refundableCap) :
    let ref := f8839RefundablePortion creditAfterMagi refundableCap
    let nonref := f8839NonrefundablePortion creditAfterMagi refundableCap
    0 ≤ ref ∧ ref ≤ refundableCap ∧ 0 ≤ nonref ∧ ref + nonref = creditAfterMagi := by
  dsimp only [f8839RefundablePortion, f8839NonrefundablePortion]
  omega

/-! ### Form 461 — Excess Business Loss Cap & Carryforward Conservation

Primary sources: `congress.usc26.2026 § 461(l)`;
`congress.pl119-21.2025 § 70601` pp. 213–214; `irs.rp-25-32.2025 § 4.31` p. 23;
`irs.dft.f461.2026` Lines 14–16; `irs.dft.i461.2026` pp. 1–4. -/

/-- Form 461 Line 16: `netBizIncome + threshold`. -/
def f461Line16 (netBizIncome threshold : Int) : Int :=
  netBizIncome + max 0 threshold

/-- Form 461 disallowed excess business loss routed to Schedule 1 Line 8p (and NOL carryforward). -/
def f461ExcessBusinessLoss (netBizIncome threshold : Int) : Int :=
  max 0 (-(f461Line16 netBizIncome threshold))

/-- Business loss allowed in the current tax year under IRC § 461(l). -/
def f461AllowedLoss (netBizIncome threshold : Int) : Int :=
  min (max 0 (-netBizIncome)) (max 0 threshold)

/-- Form 461 loss conservation: allowed current-year loss plus excess business loss carryforward
    equals total business loss magnitude, with allowed loss capped at `threshold`. -/
theorem f461_loss_conservation (netBizIncome threshold : Int)
    (hloss : netBizIncome ≤ 0) (hthr : 0 ≤ threshold) :
    let allowed := f461AllowedLoss netBizIncome threshold
    let ebl := f461ExcessBusinessLoss netBizIncome threshold
    allowed + ebl = -netBizIncome ∧ 0 ≤ allowed ∧ allowed ≤ threshold ∧ 0 ≤ ebl := by
  unfold f461AllowedLoss f461ExcessBusinessLoss f461Line16
  dsimp only
  omega

/-- Losses within the statutory threshold produce zero disallowed excess business loss. -/
theorem f461_zero_within_threshold (netBizIncome threshold : Int)
    (hthr : 0 ≤ threshold) (hwithin : -threshold ≤ netBizIncome) :
    f461ExcessBusinessLoss netBizIncome threshold = 0 := by
  unfold f461ExcessBusinessLoss f461Line16
  omega

/-- TY2026 MFJ threshold (`$512,000`) produces no greater disallowed loss than Single/Other (`$256,000`). -/
theorem f461_mfj_le_other (netBizIncome : Int) :
    f461ExcessBusinessLoss netBizIncome 51200000 ≤ f461ExcessBusinessLoss netBizIncome 25600000 := by
  unfold f461ExcessBusinessLoss f461Line16
  omega

/-! ### Form 8829 / Schedule C Line 30 — Home-Office Simplified `$5/sqft` & Income Cap

Primary sources: `congress.usc26.2026 § 280A(c)(5)`;
`irs.rp-13-13.2013 §§ 4.01, 4.04, 4.08`; `irs.f1040sc.2026` Line 30;
`irs.dft.i1040sc.2026` pp. 11–13; `irs.f8829.2026` Lines 1–44. -/

/-- Simplified home-office allowable square footage capped at `300` sq ft. -/
def f8829SimplifiedSqft (sqft : Int) : Int :=
  min (max 0 sqft) 300

/-- Simplified home-office tentative deduction at `$5.00/sqft` (`500` cents/sqft). -/
def f8829SimplifiedTentative (sqft : Int) : Int :=
  f8829SimplifiedSqft sqft * 500

/-- Simplified home-office allowable deduction capped by tentative business profit. -/
def f8829SimplifiedDeduction (tentativeProfit sqft : Int) : Int :=
  min (max 0 tentativeProfit) (f8829SimplifiedTentative sqft)

/-- Form 8829 Part II operating expenses allowed against remaining business income. -/
def f8829OperatingAllowed (remIncome opExpenses : Int) : Int :=
  min (max 0 remIncome) (max 0 opExpenses)

/-- Form 8829 Part IV operating expense carryforward (Line 43). -/
def f8829OperatingCarryforward (remIncome opExpenses : Int) : Int :=
  max 0 (max 0 opExpenses - f8829OperatingAllowed remIncome opExpenses)

/-- Simplified home-office deduction is bounded in `[0, $1,500]`, by tentative profit,
    and by `$5.00 * max 0 sqft`. -/
theorem f8829Simplified_bounds (tentativeProfit sqft : Int) :
    let ded := f8829SimplifiedDeduction tentativeProfit sqft
    0 ≤ ded ∧ ded ≤ 150000 ∧ ded ≤ max 0 tentativeProfit ∧ ded ≤ max 0 sqft * 500 := by
  unfold f8829SimplifiedDeduction f8829SimplifiedTentative f8829SimplifiedSqft
  dsimp only
  omega

/-- With zero or negative tentative profit, the simplified home-office deduction is zero. -/
theorem f8829Simplified_zero_on_loss (tentativeProfit sqft : Int) (hloss : tentativeProfit ≤ 0) :
    f8829SimplifiedDeduction tentativeProfit sqft = 0 := by
  unfold f8829SimplifiedDeduction f8829SimplifiedTentative f8829SimplifiedSqft
  omega

/-- Simplified home-office deduction is non-decreasing in square footage. -/
theorem f8829Simplified_mono_sqft (tentativeProfit sqft₁ sqft₂ : Int) (hle : sqft₁ ≤ sqft₂) :
    f8829SimplifiedDeduction tentativeProfit sqft₁ ≤
    f8829SimplifiedDeduction tentativeProfit sqft₂ := by
  unfold f8829SimplifiedDeduction f8829SimplifiedTentative f8829SimplifiedSqft
  omega

/-- Form 8829 operating expense deduction plus carryforward conserves total operating expenses. -/
theorem f8829Operating_conservation (remIncome opExpenses : Int) (hop : 0 ≤ opExpenses) :
    f8829OperatingAllowed remIncome opExpenses +
    f8829OperatingCarryforward remIncome opExpenses = opExpenses := by
  dsimp only [f8829OperatingAllowed, f8829OperatingCarryforward]
  omega

end T4A.Spec
