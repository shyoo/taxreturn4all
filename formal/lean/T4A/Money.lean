namespace T4A

/-- Integer division rounded half away from zero, matching `div_round_half_away`
    in `crates/t4a-money/src/lib.rs` (truncated division via `Int.tdiv` / `Int.tmod`). -/
def divRoundHalfAway (n d : Int) : Int :=
  let q := n.tdiv d
  let r := n.tmod d
  let absR := if r < 0 then -r else r
  let absD := if d < 0 then -d else d
  if 2 * absR ≥ absD then
    if (n < 0) != (d < 0) then q - 1 else q + 1
  else
    q

/-- IRS Form 1040 whole-dollar rounding (in cents), matching `Money::round_dollars`:
    amounts under 50 cents round toward zero, 50 cents and above round away from zero. -/
def roundDollars (cents : Int) : Int :=
  divRoundHalfAway cents 100 * 100

theorem divRoundHalfAway_zero (d : Int) (hd : d ≠ 0) :
    divRoundHalfAway 0 d = 0 := by
  simp only [divRoundHalfAway, Int.zero_tdiv, Int.zero_tmod]
  split <;> omega

theorem divRoundHalfAway_neg (n d : Int) (hd : d ≠ 0) :
    divRoundHalfAway (-n) d = -divRoundHalfAway n d := by
  by_cases hn0 : n = 0
  · subst hn0
    simp [divRoundHalfAway_zero d hd]
  · simp only [divRoundHalfAway, Int.neg_tdiv, Int.neg_tmod]
    have hrem : (if -n.tmod d < 0 then -(-n.tmod d) else -n.tmod d) =
        (if n.tmod d < 0 then -n.tmod d else n.tmod d) := by omega
    rw [hrem]
    by_cases hcond : 2 * (if n.tmod d < 0 then -n.tmod d else n.tmod d) ≥ (if d < 0 then -d else d)
    · simp only [hcond, ↓reduceIte]
      by_cases hn_neg : n < 0 <;> by_cases hd_neg : d < 0
      · have hnn : ¬ (-n < 0) := by omega
        simp [hn_neg, hd_neg]; omega
      · have hnn : ¬ (-n < 0) := by omega
        simp [hn_neg, hd_neg]; omega
      · have hnn : -n < 0 := by omega
        simp [hn_neg, hd_neg]; omega
      · have hnn : -n < 0 := by omega
        simp [hn_neg, hd_neg]; omega
    · simp only [hcond, ↓reduceIte]

theorem divRoundHalfAway_nonneg {n d : Int} (hn : 0 ≤ n) (hd : 0 < d) :
    0 ≤ divRoundHalfAway n d := by
  simp only [divRoundHalfAway]
  have hq : 0 ≤ n.tdiv d := Int.tdiv_nonneg hn (by omega)
  have hnot_n : ¬ (n < 0) := by omega
  have hnot_d : ¬ (d < 0) := by omega
  simp only [hnot_n, hnot_d, bne_self_eq_false, Bool.false_eq_true, ↓reduceIte, decide_false]
  split <;> omega

theorem divRoundHalfAway_nonpos {n d : Int} (hn : n ≤ 0) (hd : 0 < d) :
    divRoundHalfAway n d ≤ 0 := by
  have h := divRoundHalfAway_nonneg (n := -n) (d := d) (by omega) hd
  rw [divRoundHalfAway_neg n d (by omega)] at h
  omega

theorem divRoundHalfAway_exact_nonneg {n d : Int} (hn : 0 ≤ n) (hd : 0 < d) :
    2 * (d * divRoundHalfAway n d) - d ≤ 2 * n ∧
    2 * n < 2 * (d * divRoundHalfAway n d) + d := by
  simp only [divRoundHalfAway]
  have hdiv : d * n.tdiv d + n.tmod d = n := Int.mul_tdiv_add_tmod n d
  have hr_nn : 0 ≤ n.tmod d := Int.tmod_nonneg d hn
  have hr_lt : n.tmod d < d := Int.tmod_lt_of_pos n hd
  have hnot_n : ¬ (n < 0) := by omega
  have hnot_d : ¬ (d < 0) := by omega
  have habsR : (if n.tmod d < 0 then -n.tmod d else n.tmod d) = n.tmod d := by omega
  simp only [habsR, hnot_n, hnot_d, bne_self_eq_false, Bool.false_eq_true, ↓reduceIte, decide_false]
  split
  · rw [Int.mul_add, Int.mul_one]
    constructor <;> omega
  · constructor <;> omega

theorem divRoundHalfAway_exact_nonpos {n d : Int} (hn : n ≤ 0) (hd : 0 < d) :
    2 * (d * divRoundHalfAway n d) - d < 2 * n ∧
    2 * n ≤ 2 * (d * divRoundHalfAway n d) + d := by
  have h := divRoundHalfAway_exact_nonneg (n := -n) (d := d) (by omega) hd
  rw [divRoundHalfAway_neg n d (by omega), Int.mul_neg] at h
  omega

theorem divRoundHalfAway_mono {n₁ n₂ d : Int} (hle : n₁ ≤ n₂) (hd : 0 < d) :
    divRoundHalfAway n₁ d ≤ divRoundHalfAway n₂ d := by
  have mul_lt_cancel : ∀ a b : Int, 2 * (d * a) < 2 * (d * b) + 2 * d → a ≤ b := by
    intro a b hab
    by_cases hle' : a ≤ b
    · exact hle'
    · have hge : b + 1 ≤ a := by omega
      have hmul : d * (b + 1) ≤ d * a := Int.mul_le_mul_of_nonneg_left hge (by omega)
      rw [Int.mul_add, Int.mul_one] at hmul
      omega
  by_cases h₁ : 0 ≤ n₁
  · have h₂ : 0 ≤ n₂ := by omega
    have hb₁ := divRoundHalfAway_exact_nonneg h₁ hd
    have hb₂ := divRoundHalfAway_exact_nonneg h₂ hd
    apply mul_lt_cancel
    omega
  · by_cases h₂ : 0 ≤ n₂
    · have hq₁ : divRoundHalfAway n₁ d ≤ 0 := divRoundHalfAway_nonpos (by omega) hd
      have hq₂ : 0 ≤ divRoundHalfAway n₂ d := divRoundHalfAway_nonneg h₂ hd
      omega
    · have hb₁ := divRoundHalfAway_exact_nonpos (n := n₁) (by omega) hd
      have hb₂ := divRoundHalfAway_exact_nonpos (n := n₂) (by omega) hd
      apply mul_lt_cancel
      omega

theorem divRoundHalfAway_mul_cancel (k d : Int) (hd : 0 < d) :
    divRoundHalfAway (k * d) d = k := by
  simp only [divRoundHalfAway]
  have hq : (k * d).tdiv d = k := Int.mul_tdiv_cancel k (by omega)
  have hdiv : d * (k * d).tdiv d + (k * d).tmod d = k * d := Int.mul_tdiv_add_tmod (k * d) d
  rw [hq, Int.mul_comm d k] at hdiv
  have hr : (k * d).tmod d = 0 := by omega
  rw [hq, hr]
  split <;> omega

/-- Exact IRS Form 1040 rounding bound and half-away tie-breaking:
    `roundDollars n` is a whole-dollar amount (multiple of 100 cents),
    rounds `[k.50, (k+1).50)` to `k+1` dollars for `n ≥ 0`, and
    rounds `(-(k+1).50, -k.50]` to `-(k+1)` dollars for `n ≤ 0`. -/
theorem roundDollars_exact (n : Int) :
    roundDollars n % 100 = 0 ∧
    (0 ≤ n → roundDollars n - 50 ≤ n ∧ n < roundDollars n + 50) ∧
    (n ≤ 0 → roundDollars n - 50 < n ∧ n ≤ roundDollars n + 50) := by
  unfold roundDollars
  refine ⟨by omega, ?_, ?_⟩
  · intro hn
    have hb := divRoundHalfAway_exact_nonneg hn (by omega : 0 < (100 : Int))
    omega
  · intro hn
    have hb := divRoundHalfAway_exact_nonpos hn (by omega : 0 < (100 : Int))
    omega

/-- Odd symmetry: `roundDollars (-n) = -roundDollars n`. -/
theorem roundDollars_neg (n : Int) : roundDollars (-n) = -roundDollars n := by
  unfold roundDollars
  rw [divRoundHalfAway_neg n 100 (by omega), Int.neg_mul]

/-- Idempotency: `roundDollars (roundDollars n) = roundDollars n`. -/
theorem roundDollars_idem (n : Int) : roundDollars (roundDollars n) = roundDollars n := by
  unfold roundDollars
  rw [divRoundHalfAway_mul_cancel (divRoundHalfAway n 100) 100 (by omega)]

/-- Monotonicity: `n₁ ≤ n₂ → roundDollars n₁ ≤ roundDollars n₂`. -/
theorem roundDollars_mono {n₁ n₂ : Int} (h : n₁ ≤ n₂) :
    roundDollars n₁ ≤ roundDollars n₂ := by
  unfold roundDollars
  have hm := divRoundHalfAway_mono h (by omega : 0 < (100 : Int))
  omega

end T4A
