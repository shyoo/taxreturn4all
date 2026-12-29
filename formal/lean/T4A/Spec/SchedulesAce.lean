import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

/-! ### OBBBA Schedule A SALT Cap ($40,400 -> $10,000 floor, MFS half)

Primary sources: `congress.pl119-21.2025 § 70120` pp. 99–100;
`congress.usc26.2026 § 164(b)(6)`; `irs.p505.2026` pp. 3, 27; `irs.dft.f1040sa.2026` Line 5e.

Uses single-step `divRoundHalfAway (excess * 30) 10000 * 100` matching
`Money::mul_rate_dollars` in `crates/t4a-fed-2026/src/rules/scha.rs`. -/

/-- Schedule A SALT Worksheet Line 9: `$40,400` cap reduced by `30%` of MAGI over `threshold`,
    floored at `$10,000` (before MFS division by 2). -/
def schASaltPreMfsCap (magi threshold : Int) : Int :=
  let excess := max 0 (magi - threshold)
  let red := divRoundHalfAway (excess * 30) 10000 * 100
  max 1000000 (4040000 - red)

/-- Effective Schedule A SALT cap after filing-status threshold (`$505,000` / `$252,500` MFS)
    and MFS division by 2 (`mul_rate_dollars(1/2)`). -/
def schASaltCap (magi : Int) (isMfs : Bool) : Int :=
  let thr := if isMfs then 25250000 else 50500000
  let l9 := schASaltPreMfsCap magi thr
  if isMfs then divRoundHalfAway l9 200 * 100 else l9

/-- Schedule A Line 5e / SALT Worksheet Line 10: allowed SALT deduction. -/
def schASaltAllowed (saltPaid magi : Int) (isMfs : Bool) : Int :=
  min (max 0 saltPaid) (schASaltCap magi isMfs)

private theorem schASaltPreMfsCap_bounds (magi threshold : Int) :
    1000000 ≤ schASaltPreMfsCap magi threshold ∧ schASaltPreMfsCap magi threshold ≤ 4040000 := by
  unfold schASaltPreMfsCap
  dsimp only
  have hred_nn : 0 ≤ divRoundHalfAway (max 0 (magi - threshold) * 30) 10000 :=
    divRoundHalfAway_nonneg (by omega) (by omega)
  omega

/-- Non-MFS SALT cap is always bounded between `$10,000` and `$40,400`. -/
theorem schASaltCap_bounds_non_mfs (magi : Int) :
    1000000 ≤ schASaltCap magi false ∧ schASaltCap magi false ≤ 4040000 := by
  unfold schASaltCap
  simpa using schASaltPreMfsCap_bounds magi 50500000

/-- MFS SALT cap is always bounded between `$5,000` and `$20,200`. -/
theorem schASaltCap_bounds_mfs (magi : Int) :
    500000 ≤ schASaltCap magi true ∧ schASaltCap magi true ≤ 2020000 := by
  dsimp only [schASaltCap]
  simp only [↓reduceIte]
  have hb := schASaltPreMfsCap_bounds magi 25250000
  have hlo : divRoundHalfAway 1000000 200 ≤
      divRoundHalfAway (schASaltPreMfsCap magi 25250000) 200 :=
    divRoundHalfAway_mono hb.1 (by omega)
  have hhi : divRoundHalfAway (schASaltPreMfsCap magi 25250000) 200 ≤
      divRoundHalfAway 4040000 200 :=
    divRoundHalfAway_mono hb.2 (by omega)
  have h5000 : divRoundHalfAway 1000000 200 = 5000 := by decide
  have h20200 : divRoundHalfAway 4040000 200 = 20200 := by decide
  omega

/-- Schedule A SALT cap is non-increasing in MAGI. -/
theorem schASaltCap_anti_mono_magi (magi₁ magi₂ : Int) (isMfs : Bool) (hle : magi₁ ≤ magi₂) :
    schASaltCap magi₂ isMfs ≤ schASaltCap magi₁ isMfs := by
  unfold schASaltCap
  cases isMfs
  · simp only [Bool.false_eq_true, ↓reduceIte]
    unfold schASaltPreMfsCap
    dsimp only
    have hm : divRoundHalfAway (max 0 (magi₁ - 50500000) * 30) 10000 ≤
        divRoundHalfAway (max 0 (magi₂ - 50500000) * 30) 10000 := by
      apply divRoundHalfAway_mono _ (by omega : 0 < (10000 : Int))
      omega
    omega
  · simp only [↓reduceIte]
    have hpre : schASaltPreMfsCap magi₂ 25250000 ≤ schASaltPreMfsCap magi₁ 25250000 := by
      unfold schASaltPreMfsCap
      dsimp only
      have hm : divRoundHalfAway (max 0 (magi₁ - 25250000) * 30) 10000 ≤
          divRoundHalfAway (max 0 (magi₂ - 25250000) * 30) 10000 := by
        apply divRoundHalfAway_mono _ (by omega : 0 < (10000 : Int))
        omega
      omega
    have hd := divRoundHalfAway_mono hpre (by omega : 0 < (200 : Int))
    omega

/-- On the full plateau (`MAGI ≤ $252,500`), MFS SALT cap is exact half of non-MFS (`$20,200`). -/
theorem schASaltCap_mfs_exact_half_plateau (magi : Int) (hle : magi ≤ 25250000) :
    2 * schASaltCap magi true = schASaltCap magi false := by
  have hpre : ∀ thr : Int, magi ≤ thr → schASaltPreMfsCap magi thr = 4040000 := by
    intro thr hthr
    unfold schASaltPreMfsCap
    dsimp only
    have he : max 0 (magi - thr) = 0 := by omega
    rw [he, Int.zero_mul, divRoundHalfAway_zero 10000 (by omega)]
    omega
  unfold schASaltCap
  simp only [↓reduceIte, Bool.false_eq_true]
  rw [hpre 25250000 hle, hpre 50500000 (by omega)]
  have hhalf : divRoundHalfAway 4040000 200 = 20200 := by decide
  omega

/-- At the floor (`MAGI ≥ $606,334`), MFS SALT cap is exact half of non-MFS (`$5,000`). -/
theorem schASaltCap_mfs_exact_half_floor (magi : Int) (hge : 60633400 ≤ magi) :
    2 * schASaltCap magi true = schASaltCap magi false := by
  unfold schASaltCap schASaltPreMfsCap
  simp only [↓reduceIte, Bool.false_eq_true]
  have hred_floor : 30400 ≤ divRoundHalfAway (max 0 (magi - 50500000) * 30) 10000 := by
    have hbase : 30400 ≤ divRoundHalfAway (10133400 * 30) 10000 := by decide
    have hmono : divRoundHalfAway (10133400 * 30) 10000 ≤
        divRoundHalfAway (max 0 (magi - 50500000) * 30) 10000 := by
      apply divRoundHalfAway_mono _ (by omega : 0 < (10000 : Int))
      omega
    omega
  have hred_mfs : 30400 ≤ divRoundHalfAway (max 0 (magi - 25250000) * 30) 10000 := by
    have hmono : divRoundHalfAway (max 0 (magi - 50500000) * 30) 10000 ≤
        divRoundHalfAway (max 0 (magi - 25250000) * 30) 10000 := by
      apply divRoundHalfAway_mono _ (by omega : 0 < (10000 : Int))
      omega
    omega
  have hm1 : max 1000000 (4040000 - divRoundHalfAway (max 0 (magi - 25250000) * 30) 10000 * 100) = 1000000 := by omega
  have hm2 : max 1000000 (4040000 - divRoundHalfAway (max 0 (magi - 50500000) * 30) 10000 * 100) = 1000000 := by omega
  rw [hm1, hm2]
  have hhalf : divRoundHalfAway 1000000 200 = 5000 := by decide
  omega

/-- For any even-dollar pre-MFS cap, MFS cap is exact half; unconditionally it rounds up by at most `$1` when doubled. -/
theorem schASaltCap_mfs_exact_half_even_dollars (magi : Int) :
    let l9 := schASaltPreMfsCap magi 25250000
    (l9 % 200 = 0 → 2 * schASaltCap magi true = l9) ∧
    (l9 ≤ 2 * schASaltCap magi true ∧ 2 * schASaltCap magi true ≤ l9 + 100) := by
  have hb := schASaltPreMfsCap_bounds magi 25250000
  have hd_exact := divRoundHalfAway_exact_nonneg (n := schASaltPreMfsCap magi 25250000)
    (d := 200) (by omega) (by omega)
  unfold schASaltCap
  simp only [↓reduceIte]
  constructor
  · intro heven
    have hq : divRoundHalfAway (schASaltPreMfsCap magi 25250000) 200 =
        schASaltPreMfsCap magi 25250000 / 200 := by omega
    omega
  · have hmod : schASaltPreMfsCap magi 25250000 % 100 = 0 := by
      unfold schASaltPreMfsCap
      dsimp only
      omega
    omega

/-- Allowed Schedule A SALT deduction is bounded in `[0, min (max 0 saltPaid) (schASaltCap magi isMfs)]`. -/
theorem schASaltAllowed_bounds (saltPaid magi : Int) (isMfs : Bool) :
    let a := schASaltAllowed saltPaid magi isMfs
    0 ≤ a ∧ a ≤ max 0 saltPaid ∧ a ≤ schASaltCap magi isMfs := by
  unfold schASaltAllowed
  cases isMfs
  · have hc := schASaltCap_bounds_non_mfs magi; omega
  · have hc := schASaltCap_bounds_mfs magi; omega

/-- Allowed Schedule A SALT deduction is non-increasing in MAGI. -/
theorem schASaltAllowed_anti_mono_magi (saltPaid magi₁ magi₂ : Int) (isMfs : Bool)
    (hle : magi₁ ≤ magi₂) :
    schASaltAllowed saltPaid magi₂ isMfs ≤ schASaltAllowed saltPaid magi₁ isMfs := by
  have hc := schASaltCap_anti_mono_magi magi₁ magi₂ isMfs hle
  unfold schASaltAllowed
  omega

/-! ### Schedule A Medical & Dental Expenses (7.5% AGI floor)

Primary sources: `congress.usc26.2026 § 213(a)`; `irs.dft.f1040sa.2026` Lines 1–4.

Uses single-step `divRoundHalfAway (max 0 agi * 75) 100000 * 100` matching
`Money::mul_rate_dollars` in `crates/t4a-fed-2026/src/rules/scha.rs`. -/

/-- Schedule A Line 3: `7.5%` of non-negative AGI, rounded to whole dollars. -/
def schAMedicalFloor (agi : Int) : Int :=
  divRoundHalfAway (max 0 agi * 75) 100000 * 100

/-- Schedule A Line 4: deductible medical and dental expenses (`max 0 (l1 - l3)`). -/
def schAMedicalDeduction (expenses agi : Int) : Int :=
  max 0 (max 0 expenses - schAMedicalFloor agi)

/-- Schedule A Line 3 medical AGI floor is always non-negative. -/
theorem schAMedicalFloor_nonneg (agi : Int) :
    0 ≤ schAMedicalFloor agi := by
  unfold schAMedicalFloor
  have h := divRoundHalfAway_nonneg (n := max 0 agi * 75) (d := 100000) (by omega) (by omega)
  omega

/-- Schedule A Line 4 medical deduction is bounded in `[0, max 0 expenses]`. -/
theorem schAMedicalDeduction_bounds (expenses agi : Int) :
    let ded := schAMedicalDeduction expenses agi
    0 ≤ ded ∧ ded ≤ max 0 expenses := by
  have hf := schAMedicalFloor_nonneg agi
  unfold schAMedicalDeduction
  omega

/-- Schedule A Line 4 medical deduction is non-increasing in AGI. -/
theorem schAMedicalDeduction_anti_mono_agi (expenses agi₁ agi₂ : Int) (hle : agi₁ ≤ agi₂) :
    schAMedicalDeduction expenses agi₂ ≤ schAMedicalDeduction expenses agi₁ := by
  unfold schAMedicalDeduction schAMedicalFloor
  have hm : divRoundHalfAway (max 0 agi₁ * 75) 100000 ≤
      divRoundHalfAway (max 0 agi₂ * 75) 100000 := by
    apply divRoundHalfAway_mono _ (by omega : 0 < (100000 : Int))
    omega
  omega

/-! ### Schedule E / Form 8582 $25,000 Rental Special Allowance

Primary sources: `congress.usc26.2026 § 469(i)`; `irs.dft.f1040se.2026` Line 22;
`irs.dft.f8582.2026` Part II Lines 4–9; `irs.p527.2025` p. 14; `irs.p925.2025`.

Uses two-step `roundDollars (divRoundHalfAway l7 2)` matching
`.mul_rate(0.50).round_dollars()` in `crates/t4a-fed-2026/src/rules/f8582.rs`. -/

/-- Form 8582 Line 8: `min(maxAllowance, round(50% * max(0, ceiling - max(0, magi))))`. -/
def schESpecialAllowanceCap (magi ceiling maxAllowance : Int) : Int :=
  let l7 := max 0 (ceiling - max 0 magi)
  min (roundDollars (divRoundHalfAway l7 2)) (max 0 maxAllowance)

/-- Form 8582 Line 9: allowed rental real estate special allowance (`min (max 0 netLoss) l8`). -/
def schESpecialAllowance (netLoss magi ceiling maxAllowance : Int) : Int :=
  min (max 0 netLoss) (schESpecialAllowanceCap magi ceiling maxAllowance)

/-- Form 8582 Line 8 special allowance cap is bounded in `[0, maxAllowance]`. -/
theorem schESpecialAllowanceCap_bounds (magi ceiling maxAllowance : Int)
    (hmax : 0 ≤ maxAllowance) :
    let cap := schESpecialAllowanceCap magi ceiling maxAllowance
    0 ≤ cap ∧ cap ≤ maxAllowance := by
  have hhalf : 0 ≤ roundDollars (divRoundHalfAway (max 0 (ceiling - max 0 magi)) 2) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  dsimp only [schESpecialAllowanceCap]
  omega

/-- When MAGI meets or exceeds the phaseout ceiling (`$150k` / `$75k` MFS apart), the cap is zero. -/
theorem schESpecialAllowanceCap_zero_above_ceiling (magi ceiling maxAllowance : Int)
    (hmax : 0 ≤ maxAllowance) (hceil : ceiling ≤ magi) :
    schESpecialAllowanceCap magi ceiling maxAllowance = 0 := by
  unfold schESpecialAllowanceCap
  dsimp only
  have hl7 : max 0 (ceiling - max 0 magi) = 0 := by omega
  rw [hl7, divRoundHalfAway_zero 2 (by omega)]
  have hz : roundDollars 0 = 0 := by
    unfold roundDollars
    rw [divRoundHalfAway_zero 100 (by omega)]
    omega
  rw [hz]
  omega

/-- Schedule E / Form 8582 special allowance is bounded in `[0, min (max 0 netLoss) maxAllowance]`. -/
theorem schESpecialAllowance_bounds (netLoss magi ceiling maxAllowance : Int)
    (hmax : 0 ≤ maxAllowance) :
    let allow := schESpecialAllowance netLoss magi ceiling maxAllowance
    0 ≤ allow ∧ allow ≤ min (max 0 netLoss) maxAllowance := by
  have hc := schESpecialAllowanceCap_bounds magi ceiling maxAllowance hmax
  unfold schESpecialAllowance
  omega

/-- Schedule E / Form 8582 special allowance is non-increasing in MAGI. -/
theorem schESpecialAllowance_anti_mono_magi (netLoss magi₁ magi₂ ceiling maxAllowance : Int)
    (hle : magi₁ ≤ magi₂) :
    schESpecialAllowance netLoss magi₂ ceiling maxAllowance ≤
    schESpecialAllowance netLoss magi₁ ceiling maxAllowance := by
  dsimp only [schESpecialAllowance, schESpecialAllowanceCap]
  have hm : roundDollars (divRoundHalfAway (max 0 (ceiling - max 0 magi₂)) 2) ≤
      roundDollars (divRoundHalfAway (max 0 (ceiling - max 0 magi₁)) 2) := by
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (2 : Int))
    omega
  omega

end T4A.Spec
