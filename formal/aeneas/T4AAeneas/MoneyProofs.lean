import Aeneas
import T4aMoneyCore

open Aeneas Std Result t4a_money_core
open Aeneas.Std.WP

namespace T4AAeneas

/-!
# Code-Linked Phase 1B Proofs for `t4a-money-core`

Every theorem below reasons directly about the **Aeneas-extracted Lean 4 definitions** of
`crates/t4a-money-core/src/lib.rs` (zero `sorry`, zero `admit`, zero `axiom`). Each spec
proves both **panic/overflow freedom** (`Result.ok`) and **exact mathematical correctness**
against unbounded integer reference definitions matching `formal/lean/T4A/Money.lean`.
-/

/-- Pure integer specification of integer division rounded half away from zero,
    matching `divRoundHalfAway` in `formal/lean/T4A/Money.lean`. -/
def divRoundHalfAwaySpec (n d : Int) : Int :=
  let q := n.tdiv d
  let r := n.tmod d
  let absR := if r < 0 then -r else r
  let absD := if d < 0 then -d else d
  if 2 * absR ≥ absD then
    if (n < 0) != (d < 0) then q - 1 else q + 1
  else
    q

/-- Pure integer specification of IRS Form 1040 whole-dollar rounding (in cents),
    matching `roundDollars` in `formal/lean/T4A/Money.lean`. -/
def roundDollarsSpec (cents : Int) : Int :=
  divRoundHalfAwaySpec cents 100 * 100

/-! ## Pure Mathematical Lemmas for the Reference Specification -/

theorem divRoundHalfAwaySpec_zero (d : Int) (hd : d ≠ 0) :
    divRoundHalfAwaySpec 0 d = 0 := by
  simp only [divRoundHalfAwaySpec, Int.zero_tdiv, Int.zero_tmod]
  split <;> omega

theorem divRoundHalfAwaySpec_neg (n d : Int) (hd : d ≠ 0) :
    divRoundHalfAwaySpec (-n) d = -divRoundHalfAwaySpec n d := by
  by_cases hn0 : n = 0
  · subst hn0
    simp [divRoundHalfAwaySpec_zero d hd]
  · simp only [divRoundHalfAwaySpec, Int.neg_tdiv, Int.neg_tmod]
    have hrem : (if -n.tmod d < 0 then -(-n.tmod d) else -n.tmod d) =
        (if n.tmod d < 0 then -n.tmod d else n.tmod d) := by omega
    rw [hrem]
    by_cases hcond :
        2 * (if n.tmod d < 0 then -n.tmod d else n.tmod d) ≥ (if d < 0 then -d else d)
    · simp only [hcond, ↓reduceIte]
      by_cases hn_neg : n < 0 <;> by_cases hd_neg : d < 0 <;> simp [hn_neg, hd_neg] <;> omega
    · simp only [hcond, ↓reduceIte]

theorem divRoundHalfAwaySpec_nonneg {n d : Int} (hn : 0 ≤ n) (hd : 0 < d) :
    0 ≤ divRoundHalfAwaySpec n d := by
  simp only [divRoundHalfAwaySpec]
  have hq : 0 ≤ n.tdiv d := Int.tdiv_nonneg hn (by omega)
  have hnot_n : ¬ (n < 0) := by omega
  have hnot_d : ¬ (d < 0) := by omega
  simp only [hnot_n, hnot_d, bne_self_eq_false, Bool.false_eq_true, ↓reduceIte, decide_false]
  split <;> omega

theorem divRoundHalfAwaySpec_nonpos {n d : Int} (hn : n ≤ 0) (hd : 0 < d) :
    divRoundHalfAwaySpec n d ≤ 0 := by
  have h := divRoundHalfAwaySpec_nonneg (n := -n) (d := d) (by omega) hd
  rw [divRoundHalfAwaySpec_neg n d (by omega)] at h
  omega

theorem divRoundHalfAwaySpec_exact_nonneg {n d : Int} (hn : 0 ≤ n) (hd : 0 < d) :
    2 * (d * divRoundHalfAwaySpec n d) - d ≤ 2 * n ∧
    2 * n < 2 * (d * divRoundHalfAwaySpec n d) + d := by
  simp only [divRoundHalfAwaySpec]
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

theorem divRoundHalfAwaySpec_exact_nonpos {n d : Int} (hn : n ≤ 0) (hd : 0 < d) :
    2 * (d * divRoundHalfAwaySpec n d) - d < 2 * n ∧
    2 * n ≤ 2 * (d * divRoundHalfAwaySpec n d) + d := by
  have h := divRoundHalfAwaySpec_exact_nonneg (n := -n) (d := d) (by omega) hd
  rw [divRoundHalfAwaySpec_neg n d (by omega), Int.mul_neg] at h
  omega

theorem divRoundHalfAwaySpec_mono {n₁ n₂ d : Int} (hle : n₁ ≤ n₂) (hd : 0 < d) :
    divRoundHalfAwaySpec n₁ d ≤ divRoundHalfAwaySpec n₂ d := by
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
    have hb₁ := divRoundHalfAwaySpec_exact_nonneg h₁ hd
    have hb₂ := divRoundHalfAwaySpec_exact_nonneg h₂ hd
    apply mul_lt_cancel
    omega
  · by_cases h₂ : 0 ≤ n₂
    · have hq₁ : divRoundHalfAwaySpec n₁ d ≤ 0 := divRoundHalfAwaySpec_nonpos (by omega) hd
      have hq₂ : 0 ≤ divRoundHalfAwaySpec n₂ d := divRoundHalfAwaySpec_nonneg h₂ hd
      omega
    · have hb₁ := divRoundHalfAwaySpec_exact_nonpos (n := n₁) (by omega) hd
      have hb₂ := divRoundHalfAwaySpec_exact_nonpos (n := n₂) (by omega) hd
      apply mul_lt_cancel
      omega

theorem divRoundHalfAwaySpec_mul_cancel (k d : Int) (hd : 0 < d) :
    divRoundHalfAwaySpec (k * d) d = k := by
  simp only [divRoundHalfAwaySpec]
  have hq : (k * d).tdiv d = k := Int.mul_tdiv_cancel k (by omega)
  have hdiv : d * (k * d).tdiv d + (k * d).tmod d = k * d := Int.mul_tdiv_add_tmod (k * d) d
  rw [hq, Int.mul_comm d k] at hdiv
  have hr : (k * d).tmod d = 0 := by omega
  rw [hq, hr]
  split <;> omega

theorem roundDollarsSpec_exact (n : Int) :
    roundDollarsSpec n % 100 = 0 ∧
    (0 ≤ n → roundDollarsSpec n - 50 ≤ n ∧ n < roundDollarsSpec n + 50) ∧
    (n ≤ 0 → roundDollarsSpec n - 50 < n ∧ n ≤ roundDollarsSpec n + 50) := by
  unfold roundDollarsSpec
  refine ⟨by omega, ?_, ?_⟩
  · intro hn
    have hb := divRoundHalfAwaySpec_exact_nonneg hn (by omega : 0 < (100 : Int))
    omega
  · intro hn
    have hb := divRoundHalfAwaySpec_exact_nonpos hn (by omega : 0 < (100 : Int))
    omega

theorem roundDollarsSpec_neg (n : Int) : roundDollarsSpec (-n) = -roundDollarsSpec n := by
  unfold roundDollarsSpec
  rw [divRoundHalfAwaySpec_neg n 100 (by omega), Int.neg_mul]

theorem roundDollarsSpec_idem (n : Int) : roundDollarsSpec (roundDollarsSpec n) = roundDollarsSpec n := by
  unfold roundDollarsSpec
  rw [divRoundHalfAwaySpec_mul_cancel (divRoundHalfAwaySpec n 100) 100 (by omega)]

theorem roundDollarsSpec_mono {n₁ n₂ : Int} (h : n₁ ≤ n₂) :
    roundDollarsSpec n₁ ≤ roundDollarsSpec n₂ := by
  unfold roundDollarsSpec
  have hm := divRoundHalfAwaySpec_mono h (by omega : 0 < (100 : Int))
  omega

/-- Helper bound: `|n.tmod d| < |d|` for any nonzero integer `d`. -/
private theorem abs_tmod_lt_abs (n d : Int) (hd : d ≠ 0) :
    (if n.tmod d < 0 then -n.tmod d else n.tmod d) < (if d < 0 then -d else d) := by
  have h1 : ((n.tmod d).natAbs : Int) < (d.natAbs : Int) := by
    have hnat : (n.tmod d).natAbs = n.natAbs % d.natAbs := Int.natAbs_tmod n d
    have hpos : 0 < d.natAbs := Int.natAbs_pos.mpr hd
    have hlt : n.natAbs % d.natAbs < d.natAbs := Nat.mod_lt _ hpos
    omega
  omega

/-! ## Code-Linked Proofs Directly on Aeneas-Extracted `t4a_money_core` -/

@[step]
theorem abs_i64_spec (x : Std.I64) (h : I64.min < x.val) :
    abs_i64 x ⦃ y => y.val = (if x.val < 0 then -x.val else x.val) ∧ 0 ≤ y.val ⦄ := by
  unfold abs_i64
  split
  · rename_i hlt
    have hlt' : x.val < 0 := by scalar_tac
    have hne : x ≠ IScalar.min .I64 := by intro heq; rw [heq] at h; scalar_tac
    step as ⟨y, hy⟩
    have hy' : y.val = -x.val := by scalar_tac
    exact ⟨by simp [hlt', hy'], by omega⟩
  · rename_i hge
    have hge' : ¬ x.val < 0 := by scalar_tac
    simp only [spec_ok, hge', ↓reduceIte]
    exact ⟨trivial, by omega⟩

@[step]
theorem abs_i128_spec (x : Std.I128) (h : I128.min < x.val) :
    abs_i128 x ⦃ y => y.val = (if x.val < 0 then -x.val else x.val) ∧ 0 ≤ y.val ⦄ := by
  unfold abs_i128
  split
  · rename_i hlt
    have hlt' : x.val < 0 := by scalar_tac
    have hne : x ≠ IScalar.min .I128 := by intro heq; rw [heq] at h; scalar_tac
    step as ⟨y, hy⟩
    have hy' : y.val = -x.val := by scalar_tac
    exact ⟨by simp [hlt', hy'], by omega⟩
  · rename_i hge
    have hge' : ¬ x.val < 0 := by scalar_tac
    simp only [spec_ok, hge', ↓reduceIte]
    exact ⟨trivial, by omega⟩

/-- `abs_to_u128` is total on all `I128` values, including `I128.MIN`. -/
@[step]
theorem abs_to_u128_spec (x : Std.I128) :
    abs_to_u128 x ⦃ y => (y.val : Int) = (if x.val < 0 then -x.val else x.val) ⦄ := by
  unfold abs_to_u128
  split
  · rename_i hmin
    have hmin_eq : x.val = -170141183460469231731687303715884105728 := by
      have := congrArg IScalar.val hmin
      simpa [core.num.I128.MIN, I128.rMin, I128.min_eq] using this
    have hmax_val : core.num.I128.MAX.val = 170141183460469231731687303715884105727 := by
      simp [core.num.I128.MAX, I128.rMax]
    have hcast : (IScalar.hcast .U128 core.num.I128.MAX).val = 170141183460469231731687303715884105727 := by
      rw [IScalar.hcast_val_eq, hmax_val]
      decide
    change spec (Std.bind (ok (IScalar.hcast .U128 core.num.I128.MAX)) (fun i => i + 1#u128)) _
    apply spec_bind (Pₘ := fun i => i.val = 170141183460469231731687303715884105727)
    · simp only [spec_ok, hcast]
    · intro i hi
      have hbound : i.val + 1 ≤ U128.max := by rw [hi, U128.max_eq]; decide
      step as ⟨y, hy⟩
      have hy_val : y.val = 170141183460469231731687303715884105728 := by omega
      simp [hmin_eq, hy_val]
  · rename_i hnotmin
    split
    · rename_i hlt
      have hlt' : x.val < 0 := by scalar_tac
      have hne : x ≠ IScalar.min .I128 := by
        intro heq
        apply hnotmin
        have hv : x.val = core.num.I128.MIN.val := by
          rw [heq]; simp [core.num.I128.MIN, I128.rMin, I128.min_eq]
        exact IScalar.eq_of_val_eq hv
      step as ⟨negx, hnegx⟩
      have hnegx_val : negx.val = -x.val := by scalar_tac
      have hneg_nn : 0 ≤ negx.val := by omega
      have hneg_lt : negx.val < 2 ^ 128 := by scalar_tac
      rw [IScalar.hcast_val_eq]
      have hmod : negx.val % (2 ^ UScalarTy.U128.numBits : Int) = negx.val :=
        Int.emod_eq_of_lt hneg_nn (by change negx.val < 2 ^ 128; exact hneg_lt)
      rw [hmod]
      simp [hlt', hnegx_val]; omega
    · rename_i hge
      have hge' : 0 ≤ x.val := by scalar_tac
      have hx_lt : x.val < 2 ^ 128 := by scalar_tac
      simp only [spec_ok]
      rw [IScalar.hcast_val_eq]
      have hmod : x.val % (2 ^ UScalarTy.U128.numBits : Int) = x.val :=
        Int.emod_eq_of_lt hge' (by change x.val < 2 ^ 128; exact hx_lt)
      rw [hmod]
      have hnotlt : ¬ x.val < 0 := by omega
      simp [hnotlt]; omega

/-- `non_negative_cents` is total on all `I64` values. -/
@[step]
theorem non_negative_cents_spec (cents : Std.I64) :
    non_negative_cents cents ⦃ y => y.val = max 0 cents.val ∧ 0 ≤ y.val ⦄ := by
  unfold non_negative_cents
  split
  · rename_i hlt
    have hlt' : cents.val < 0 := by scalar_tac
    simp only [spec_ok]; scalar_tac
  · rename_i hge
    have hge' : 0 ≤ cents.val := by scalar_tac
    simp only [spec_ok]; omega

@[step]
theorem div_round_half_away_spec (n d : Std.I64)
    (hd_nz : d.val ≠ 0)
    (h_no_ovf : ¬ (n.val = I64.min ∧ d.val = -1))
    (hd_gt_min : I64.min < d.val)
    (hd_double : 2 * (if d.val < 0 then -d.val else d.val) ≤ I64.max)
    (hres_min : I64.min ≤ divRoundHalfAwaySpec n.val d.val)
    (hres_max : divRoundHalfAwaySpec n.val d.val ≤ I64.max) :
    div_round_half_away n d ⦃ y => y.val = divRoundHalfAwaySpec n.val d.val ⦄ := by
  unfold div_round_half_away
  step as ⟨q, hq⟩
  step as ⟨r, hr⟩
  have hr_abs_lt : (if r.val < 0 then -r.val else r.val) <
      (if d.val < 0 then -d.val else d.val) := by
    rw [hr]; exact abs_tmod_lt_abs n.val d.val hd_nz
  have hr_gt_min : I64.min < r.val := by
    rw [I64.min_eq] at hd_gt_min ⊢
    rw [I64.max_eq] at hd_double
    omega
  step as ⟨abs_r, habs_r, habs_r_nn⟩
  step as ⟨abs_d, habs_d, habs_d_nn⟩
  have h2r_le : 2 * abs_r.val ≤ I64.max := by omega
  have h2r_ge : I64.min ≤ 2 * abs_r.val := by rw [I64.min_eq]; omega
  step as ⟨twice_r, htwice_r⟩
  split
  · rename_i hge
    have hcond : 2 * (if r.val < 0 then -r.val else r.val) ≥
        (if d.val < 0 then -d.val else d.val) := by scalar_tac
    have heq_spec : divRoundHalfAwaySpec n.val d.val =
        if (n.val < 0) != (d.val < 0) then q.val - 1 else q.val + 1 := by
      simp only [divRoundHalfAwaySpec, ← hq, ← hr, hcond, ↓reduceIte]
    split
    · rename_i hsigns
      have hsigns' : (decide (n.val < 0) != decide (d.val < 0)) = true := by
        simpa [decide_eq_true_iff] using hsigns
      have hres_eq : divRoundHalfAwaySpec n.val d.val = q.val - 1 := by
        simpa [hsigns'] using heq_spec
      have hsub_min : I64.min ≤ q.val - 1 := by omega
      have hsub_max : q.val - 1 ≤ I64.max := by omega
      step as ⟨y, hy⟩
      omega
    · rename_i hsigns
      have hsigns' : (decide (n.val < 0) != decide (d.val < 0)) = false := by
        simpa [decide_eq_true_iff] using hsigns
      have hres_eq : divRoundHalfAwaySpec n.val d.val = q.val + 1 := by
        simpa [hsigns'] using heq_spec
      have hadd_min : I64.min ≤ q.val + 1 := by omega
      have hadd_max : q.val + 1 ≤ I64.max := by omega
      step as ⟨y, hy⟩
      omega
  · rename_i hlt
    have hcond : ¬ (2 * (if r.val < 0 then -r.val else r.val) ≥
        (if d.val < 0 then -d.val else d.val)) := by scalar_tac
    simp only [spec_ok, divRoundHalfAwaySpec, ← hq, ← hr, hcond, ↓reduceIte]

@[step]
theorem div_round_half_away_i128_spec (n d : Std.I128)
    (hd_nz : d.val ≠ 0)
    (h_no_ovf : ¬ (n.val = I128.min ∧ d.val = -1))
    (hd_gt_min : I128.min < d.val)
    (hd_double : 2 * (if d.val < 0 then -d.val else d.val) ≤ I128.max)
    (hres_min : I128.min ≤ divRoundHalfAwaySpec n.val d.val)
    (hres_max : divRoundHalfAwaySpec n.val d.val ≤ I128.max) :
    div_round_half_away_i128 n d ⦃ y => y.val = divRoundHalfAwaySpec n.val d.val ⦄ := by
  unfold div_round_half_away_i128
  step as ⟨q, hq⟩
  step as ⟨r, hr⟩
  have hr_abs_lt : (if r.val < 0 then -r.val else r.val) <
      (if d.val < 0 then -d.val else d.val) := by
    rw [hr]; exact abs_tmod_lt_abs n.val d.val hd_nz
  have hr_gt_min : I128.min < r.val := by
    rw [I128.min_eq] at hd_gt_min ⊢
    rw [I128.max_eq] at hd_double
    omega
  step as ⟨abs_r, habs_r, habs_r_nn⟩
  step as ⟨abs_d, habs_d, habs_d_nn⟩
  have h2r_le : 2 * abs_r.val ≤ I128.max := by omega
  have h2r_ge : I128.min ≤ 2 * abs_r.val := by rw [I128.min_eq]; omega
  step as ⟨twice_r, htwice_r⟩
  split
  · rename_i hge
    have hcond : 2 * (if r.val < 0 then -r.val else r.val) ≥
        (if d.val < 0 then -d.val else d.val) := by scalar_tac
    have heq_spec : divRoundHalfAwaySpec n.val d.val =
        if (n.val < 0) != (d.val < 0) then q.val - 1 else q.val + 1 := by
      simp only [divRoundHalfAwaySpec, ← hq, ← hr, hcond, ↓reduceIte]
    split
    · rename_i hsigns
      have hsigns' : (decide (n.val < 0) != decide (d.val < 0)) = true := by
        simpa [decide_eq_true_iff] using hsigns
      have hres_eq : divRoundHalfAwaySpec n.val d.val = q.val - 1 := by
        simpa [hsigns'] using heq_spec
      have hsub_min : I128.min ≤ q.val - 1 := by omega
      have hsub_max : q.val - 1 ≤ I128.max := by omega
      step as ⟨y, hy⟩
      omega
    · rename_i hsigns
      have hsigns' : (decide (n.val < 0) != decide (d.val < 0)) = false := by
        simpa [decide_eq_true_iff] using hsigns
      have hres_eq : divRoundHalfAwaySpec n.val d.val = q.val + 1 := by
        simpa [hsigns'] using heq_spec
      have hadd_min : I128.min ≤ q.val + 1 := by omega
      have hadd_max : q.val + 1 ≤ I128.max := by omega
      step as ⟨y, hy⟩
      omega
  · rename_i hlt
    have hcond : ¬ (2 * (if r.val < 0 then -r.val else r.val) ≥
        (if d.val < 0 then -d.val else d.val)) := by scalar_tac
    simp only [spec_ok, divRoundHalfAwaySpec, ← hq, ← hr, hcond, ↓reduceIte]

@[step]
theorem round_dollars_cents_spec (cents : Std.I64)
    (hlo : I64.min + 100 ≤ cents.val) (hhi : cents.val ≤ I64.max - 100) :
    round_dollars_cents cents ⦃ y =>
      y.val = roundDollarsSpec cents.val ∧ y.val % 100 = 0 ⦄ := by
  have h100_bounds := roundDollarsSpec_exact cents.val
  have hmin_div : I64.min ≤ divRoundHalfAwaySpec cents.val 100 := by
    rw [I64.min_eq] at hlo ⊢; rw [I64.max_eq] at hhi
    unfold roundDollarsSpec at h100_bounds; omega
  have hmax_div : divRoundHalfAwaySpec cents.val 100 ≤ I64.max := by
    rw [I64.min_eq] at hlo; rw [I64.max_eq] at hhi ⊢
    unfold roundDollarsSpec at h100_bounds; omega
  unfold round_dollars_cents
  step as ⟨d, hd⟩
  have hmul_lo : I64.min ≤ d.val * 100 := by
    rw [hd]; unfold roundDollarsSpec at h100_bounds; omega
  have hmul_hi : d.val * 100 ≤ I64.max := by
    rw [hd]; unfold roundDollarsSpec at h100_bounds; omega
  step as ⟨y, hy⟩
  refine ⟨?_, ?_⟩
  · rw [hy, hd]; rfl
  · rw [hy, hd]; omega

/-- Direct code-level IRS Form 1040 whole-dollar rounding tie-breaking theorem on the
    extracted Rust function `round_dollars_cents`. -/
theorem round_dollars_cents_exact_bounds (cents : Std.I64)
    (hlo : I64.min + 100 ≤ cents.val) (hhi : cents.val ≤ I64.max - 100) :
    round_dollars_cents cents ⦃ y =>
      y.val % 100 = 0 ∧
      (0 ≤ cents.val → y.val - 50 ≤ cents.val ∧ cents.val < y.val + 50) ∧
      (cents.val ≤ 0 → y.val - 50 < cents.val ∧ cents.val ≤ y.val + 50) ⦄ := by
  apply spec_mono (round_dollars_cents_spec cents hlo hhi)
  intro y ⟨hy, _⟩
  rw [hy]
  exact roundDollarsSpec_exact cents.val

/-- Direct code-level odd symmetry on the extracted Rust function `round_dollars_cents`. -/
theorem round_dollars_cents_neg (cents negCents : Std.I64)
    (hneg : negCents.val = -cents.val)
    (hlo : I64.min + 101 ≤ cents.val) (hhi : cents.val ≤ I64.max - 100) :
    round_dollars_cents cents ⦃ y =>
      round_dollars_cents negCents ⦃ y' => y'.val = -y.val ⦄ ⦄ := by
  have hlo_w : I64.min + 100 ≤ cents.val := by omega
  have hlo' : I64.min + 100 ≤ negCents.val := by
    have := I64.min_eq; have := I64.max_eq; omega
  have hhi' : negCents.val ≤ I64.max - 100 := by
    have := I64.min_eq; have := I64.max_eq; omega
  apply spec_mono (round_dollars_cents_spec cents hlo_w hhi)
  intro y ⟨hy, _⟩
  apply spec_mono (round_dollars_cents_spec negCents hlo' hhi')
  intro y' ⟨hy', _⟩
  rw [hy, hy', hneg, roundDollarsSpec_neg]

/-- Direct code-level idempotency on the extracted Rust function `round_dollars_cents`. -/
theorem round_dollars_cents_idem (cents : Std.I64)
    (hlo : I64.min + 100 ≤ cents.val) (hhi : cents.val ≤ I64.max - 100) :
    (do let y ← round_dollars_cents cents; round_dollars_cents y) ⦃ z =>
      round_dollars_cents cents ⦃ y => z.val = y.val ⦄ ⦄ := by
  step as ⟨y, hy, _⟩
  have hb := roundDollarsSpec_exact cents.val
  have hlo_y : I64.min + 100 ≤ y.val := by
    rw [hy]; rw [I64.min_eq] at hlo ⊢; rw [I64.max_eq] at hhi; omega
  have hhi_y : y.val ≤ I64.max - 100 := by
    rw [hy]; rw [I64.min_eq] at hlo; rw [I64.max_eq] at hhi ⊢; omega
  step as ⟨z, hz, _⟩
  apply spec_mono (round_dollars_cents_spec cents hlo hhi)
  intro y' ⟨hy', _⟩
  rw [hz, hy, hy', roundDollarsSpec_idem]

/-- Direct code-level monotonicity on the extracted Rust function `round_dollars_cents`. -/
theorem round_dollars_cents_mono (c₁ c₂ : Std.I64) (hle : c₁.val ≤ c₂.val)
    (hlo₁ : I64.min + 100 ≤ c₁.val) (hhi₁ : c₁.val ≤ I64.max - 100)
    (hlo₂ : I64.min + 100 ≤ c₂.val) (hhi₂ : c₂.val ≤ I64.max - 100) :
    round_dollars_cents c₁ ⦃ y₁ =>
      round_dollars_cents c₂ ⦃ y₂ => y₁.val ≤ y₂.val ⦄ ⦄ := by
  apply spec_mono (round_dollars_cents_spec c₁ hlo₁ hhi₁)
  intro y₁ ⟨hy₁, _⟩
  apply spec_mono (round_dollars_cents_spec c₂ hlo₂ hhi₂)
  intro y₂ ⟨hy₂, _⟩
  rw [hy₁, hy₂]
  exact roundDollarsSpec_mono hle

/-- `truncate_dollars_cents` is total on all `I64` values. -/
@[step]
theorem truncate_dollars_cents_spec (cents : Std.I64) :
    truncate_dollars_cents cents ⦃ y =>
      y.val = (cents.val.tdiv 100) * 100 ∧ y.val % 100 = 0 ⦄ := by
  unfold truncate_dollars_cents
  step as ⟨q, hq⟩
  have hdiv : 100 * cents.val.tdiv 100 + cents.val.tmod 100 = cents.val :=
    Int.mul_tdiv_add_tmod cents.val 100
  have hrem_lo : -100 < cents.val.tmod 100 := by
    have := abs_tmod_lt_abs cents.val 100 (by omega); omega
  have hrem_hi : cents.val.tmod 100 < 100 := by
    have := abs_tmod_lt_abs cents.val 100 (by omega); omega
  have hc_b : I64.min ≤ cents.val ∧ cents.val ≤ I64.max := by scalar_tac
  have hlo_q : I64.min ≤ q.val * 100 := by
    rw [hq]
    by_cases hnn : 0 ≤ cents.val
    · have : 0 ≤ cents.val.tmod 100 := Int.tmod_nonneg 100 hnn; have := I64.min_eq; omega
    · have : cents.val.tmod 100 ≤ 0 := by
        have := Int.tmod_nonneg 100 (show 0 ≤ -cents.val by omega)
        rw [Int.neg_tmod] at this; omega
      have := I64.min_eq; omega
  have hhi_q : q.val * 100 ≤ I64.max := by
    rw [hq]
    by_cases hnn : 0 ≤ cents.val
    · have : 0 ≤ cents.val.tmod 100 := Int.tmod_nonneg 100 hnn; have := I64.max_eq; omega
    · have : cents.val.tmod 100 ≤ 0 := by
        have := Int.tmod_nonneg 100 (show 0 ≤ -cents.val by omega)
        rw [Int.neg_tmod] at this; omega
      have := I64.max_eq; omega
  step as ⟨y, hy⟩
  refine ⟨?_, ?_⟩
  · rw [hy, hq]
  · rw [hy, hq]; omega

@[step]
theorem mul_div_round_spec (value : Std.I64) (num den : Std.I128)
    (hprod_lo : I128.min ≤ value.val * num.val)
    (hprod_hi : value.val * num.val ≤ I128.max)
    (hden_nz : den.val ≠ 0)
    (h_no_ovf : ¬ (value.val * num.val = I128.min ∧ den.val = -1))
    (hden_gt_min : I128.min < den.val)
    (hden_double : 2 * (if den.val < 0 then -den.val else den.val) ≤ I128.max)
    (hres_lo : I64.min ≤ divRoundHalfAwaySpec (value.val * num.val) den.val)
    (hres_hi : divRoundHalfAwaySpec (value.val * num.val) den.val ≤ I64.max) :
    mul_div_round value num den ⦃ y =>
      y.val = divRoundHalfAwaySpec (value.val * num.val) den.val ⦄ := by
  have hi64_le_i128_max : I64.max ≤ I128.max := by rw [I64.max_eq, I128.max_eq]; decide
  have hi128_min_le_i64 : I128.min ≤ I64.min := by rw [I64.min_eq, I128.min_eq]; decide
  have hrounded_lo : I128.min ≤ divRoundHalfAwaySpec (value.val * num.val) den.val := by omega
  have hrounded_hi : divRoundHalfAwaySpec (value.val * num.val) den.val ≤ I128.max := by omega
  unfold mul_div_round
  have hv_cast : (IScalar.cast .I128 value).val = value.val :=
    IScalar.val_mod_pow_greater_numBits .I128 value (by decide)
  apply spec_bind (Pₘ := fun v => v.val = value.val)
  · simp only [lift, spec_ok, hv_cast]
  · intro v hv
    have hprod_lo' : I128.min ≤ v.val * num.val := by rw [hv]; exact hprod_lo
    have hprod_hi' : v.val * num.val ≤ I128.max := by rw [hv]; exact hprod_hi
    step as ⟨prod, hprod⟩
    have hprod_eq : prod.val = value.val * num.val := by rw [hprod, hv]
    have h_no_ovf' : ¬ (prod.val = I128.min ∧ den.val = -1) := by rw [hprod_eq]; exact h_no_ovf
    have hres_lo' : I128.min ≤ divRoundHalfAwaySpec prod.val den.val := by
      rw [hprod_eq]; exact hrounded_lo
    have hres_hi' : divRoundHalfAwaySpec prod.val den.val ≤ I128.max := by
      rw [hprod_eq]; exact hrounded_hi
    step as ⟨rounded, hrounded⟩
    have hmin_cast : (IScalar.cast .I128 core.num.I64.MIN).val = I64.min := by
      rw [IScalar.val_mod_pow_greater_numBits .I128 core.num.I64.MIN (by decide)]
      simp [core.num.I64.MIN, I64.rMin, I64.min_eq]
    have hmax_cast : (IScalar.cast .I128 core.num.I64.MAX).val = I64.max := by
      rw [IScalar.val_mod_pow_greater_numBits .I128 core.num.I64.MAX (by decide)]
      simp [core.num.I64.MAX, I64.rMax, I64.max_eq]
    apply spec_bind (Pₘ := fun i2 => i2.val = I64.min)
    · simp only [lift, spec_ok, hmin_cast]
    · intro i2 hi2
      have hge : rounded ≥ i2 := by scalar_tac
      apply spec_bind (Pₘ := fun _ => True)
      · simp [massert, hge]
      · intro _ _
        apply spec_bind (Pₘ := fun i3 => i3.val = I64.max)
        · simp only [lift, spec_ok, hmax_cast]
        · intro i3 hi3
          have hle : rounded ≤ i3 := by scalar_tac
          apply spec_bind (Pₘ := fun _ => True)
          · simp [massert, hle]
          · intro _ _
            simp only [spec_ok]
            have hcast_eq : (IScalar.cast .I64 rounded).val = rounded.val := by
              apply IScalar.val_mod_pow_inBounds
              · rw [I64.min_eq] at hres_lo; rw [hrounded, hprod_eq]
                change -2 ^ 63 ≤ divRoundHalfAwaySpec (value.val * num.val) den.val; omega
              · rw [I64.max_eq] at hres_hi; rw [hrounded, hprod_eq]
                change divRoundHalfAwaySpec (value.val * num.val) den.val < 2 ^ 63; omega
            rw [hcast_eq, hrounded, hprod_eq]

@[step]
theorem mul_rate_cents_spec (cents : Std.I64) (rate : ExactRate)
    (hprod_lo : I128.min ≤ cents.val * rate.num.val)
    (hprod_hi : cents.val * rate.num.val ≤ I128.max)
    (hden_nz : rate.den.val ≠ 0)
    (h_no_ovf : ¬ (cents.val * rate.num.val = I128.min ∧ rate.den.val = -1))
    (hden_gt_min : I128.min < rate.den.val)
    (hden_double : 2 * (if rate.den.val < 0 then -rate.den.val else rate.den.val) ≤ I128.max)
    (hres_lo : I64.min ≤ divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val)
    (hres_hi : divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val ≤ I64.max) :
    mul_rate_cents cents rate ⦃ y =>
      y.val = divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val ⦄ := by
  unfold mul_rate_cents
  exact mul_div_round_spec cents rate.num rate.den hprod_lo hprod_hi hden_nz h_no_ovf
    hden_gt_min hden_double hres_lo hres_hi

@[step]
theorem mul_rate_dollars_cents_spec (cents : Std.I64) (rate : ExactRate)
    (hden100_lo : I128.min ≤ rate.den.val * 100)
    (hden100_hi : rate.den.val * 100 ≤ I128.max)
    (hprod_lo : I128.min ≤ cents.val * rate.num.val)
    (hprod_hi : cents.val * rate.num.val ≤ I128.max)
    (hden_nz : rate.den.val ≠ 0)
    (hden_gt_min : I128.min < rate.den.val * 100)
    (hden_double : 2 * (if rate.den.val * 100 < 0 then -(rate.den.val * 100) else rate.den.val * 100) ≤ I128.max)
    (hres_lo : I64.min ≤ divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100)
    (hres_hi : divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100 ≤ I64.max) :
    mul_rate_dollars_cents cents rate ⦃ y =>
      y.val = divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100 ∧
      y.val % 100 = 0 ⦄ := by
  unfold mul_rate_dollars_cents
  step as ⟨den100, hden100⟩
  have hden100_nz : den100.val ≠ 0 := by omega
  have h_no_ovf : ¬ (cents.val * rate.num.val = I128.min ∧ den100.val = -1) := by omega
  have hq_lo : I64.min ≤ divRoundHalfAwaySpec (cents.val * rate.num.val) den100.val := by
    rw [hden100]; rw [I64.min_eq] at hres_lo ⊢; rw [I64.max_eq] at hres_hi; omega
  have hq_hi : divRoundHalfAwaySpec (cents.val * rate.num.val) den100.val ≤ I64.max := by
    rw [hden100]; rw [I64.min_eq] at hres_lo; rw [I64.max_eq] at hres_hi ⊢; omega
  apply spec_bind (mul_div_round_spec cents rate.num den100 hprod_lo hprod_hi hden100_nz h_no_ovf
    (by rw [hden100]; exact hden_gt_min) (by rw [hden100]; exact hden_double) hq_lo hq_hi)
  intro q hq
  have hmul_lo : I64.min ≤ q.val * 100 := by rw [hq, hden100]; exact hres_lo
  have hmul_hi : q.val * 100 ≤ I64.max := by rw [hq, hden100]; exact hres_hi
  step as ⟨y, hy⟩
  refine ⟨?_, ?_⟩
  · rw [hy, hq, hden100]
  · rw [hy, hq, hden100]; omega

/-- `div_rate_ceil_dollars_cents` safely returns `none` for any non-positive rate numerator or
    denominator. -/
theorem div_rate_ceil_dollars_cents_nonpos_none (cents : Std.I64) (rate : ExactRate)
    (h : rate.num.val ≤ 0 ∨ rate.den.val ≤ 0) :
    div_rate_ceil_dollars_cents cents rate = ok none := by
  unfold div_rate_ceil_dollars_cents
  rcases h with hnum | hden
  · have : rate.num ≤ 0#i128 := by scalar_tac
    simp [this]
  · by_cases hnum : rate.num ≤ 0#i128
    · simp [hnum]
    · have : rate.den ≤ 0#i128 := by scalar_tac
      simp [hnum, this]

/-- For positive rates with non-overflowing `I128` intermediates, `div_rate_ceil_dollars_cents`
    is panic-free and computes the exact ceiling whole-dollar amount (or `none` if outside
    `I64`). -/
@[step]
theorem div_rate_ceil_dollars_cents_spec (cents : Std.I64) (rate : ExactRate)
    (hnum_pos : 0 < rate.num.val)
    (hden_pos : 0 < rate.den.val)
    (hn_lo : I128.min ≤ cents.val * rate.den.val)
    (hn_hi : cents.val * rate.den.val ≤ I128.max)
    (hd_hi : rate.num.val * 100 ≤ I128.max) :
    div_rate_ceil_dollars_cents cents rate ⦃ opt =>
      let n := cents.val * rate.den.val
      let d := rate.num.val * 100
      let q := if n.tmod d > 0 then n.tdiv d + 1 else n.tdiv d
      match opt with
      | none => q < I64.min.tdiv 100 ∨ q > I64.max.tdiv 100
      | some y =>
        y.val = q * 100 ∧
        y.val % 100 = 0 ∧
        I64.min.tdiv 100 ≤ q ∧ q ≤ I64.max.tdiv 100 ⦄ := by
  unfold div_rate_ceil_dollars_cents
  have hnot_num : ¬ (rate.num ≤ 0#i128) := by scalar_tac
  have hnot_den : ¬ (rate.den ≤ 0#i128) := by scalar_tac
  simp only [hnot_num, hnot_den, ↓reduceIte]
  have hc_cast : (IScalar.cast .I128 cents).val = cents.val :=
    IScalar.val_mod_pow_greater_numBits .I128 cents (by decide)
  apply spec_bind (Pₘ := fun c128 => c128.val = cents.val)
  · simp only [lift, spec_ok, hc_cast]
  · intro c128 hc128
    have hn_lo' : I128.min ≤ c128.val * rate.den.val := by rw [hc128]; exact hn_lo
    have hn_hi' : c128.val * rate.den.val ≤ I128.max := by rw [hc128]; exact hn_hi
    step as ⟨prod, hprod⟩
    have hprod_eq : prod.val = cents.val * rate.den.val := by rw [hprod, hc128]
    have hd_lo : I128.min ≤ rate.num.val * 100 := by rw [I128.min_eq]; omega
    step as ⟨d, hd⟩
    have hd_pos : 0 < d.val := by omega
    have hd_nz : d.val ≠ 0 := by omega
    have hno_ovf : ¬ (prod.val = I128.min ∧ d.val = -1) := by omega
    step as ⟨q0, hq0⟩
    step as ⟨r0, hr0⟩
    have hq_spec : ∀ (q : Std.I128),
        q.val = (if (cents.val * rate.den.val).tmod (rate.num.val * 100) > 0
                 then (cents.val * rate.den.val).tdiv (rate.num.val * 100) + 1
                 else (cents.val * rate.den.val).tdiv (rate.num.val * 100)) →
        (Std.bind div_rate_ceil_dollars_cents.MIN_Q fun i1 =>
          if q < i1 then ok none
          else Std.bind div_rate_ceil_dollars_cents.MAX_Q fun i2 =>
            if q > i2 then ok none
            else Std.bind (q * 100#i128) fun i3 =>
              Std.bind (lift (IScalar.cast .I64 i3)) fun i4 =>
                ok (some i4)) ⦃ opt =>
          let n := cents.val * rate.den.val
          let d' := rate.num.val * 100
          let q' := if n.tmod d' > 0 then n.tdiv d' + 1 else n.tdiv d'
          match opt with
          | none => q' < I64.min.tdiv 100 ∨ q' > I64.max.tdiv 100
          | some y =>
            y.val = q' * 100 ∧
            y.val % 100 = 0 ∧
            I64.min.tdiv 100 ≤ q' ∧ q' ≤ I64.max.tdiv 100 ⦄ := by
      intro q hq_val
      have hminq_spec : div_rate_ceil_dollars_cents.MIN_Q ⦃ mq => mq.val = I64.min.tdiv 100 ⦄ := by
        unfold div_rate_ceil_dollars_cents.MIN_Q
        have hmc : (IScalar.cast .I128 core.num.I64.MIN).val = I64.min := by
          rw [IScalar.val_mod_pow_greater_numBits .I128 core.num.I64.MIN (by decide)]
          simp [core.num.I64.MIN, I64.rMin, I64.min_eq]
        apply spec_bind (Pₘ := fun i => i.val = I64.min)
        · simp only [lift, spec_ok, hmc]
        · intro i hi
          step as ⟨mq, hmq⟩
          rw [hmq, hi]
      have hmaxq_spec : div_rate_ceil_dollars_cents.MAX_Q ⦃ mq => mq.val = I64.max.tdiv 100 ⦄ := by
        unfold div_rate_ceil_dollars_cents.MAX_Q
        have hmc : (IScalar.cast .I128 core.num.I64.MAX).val = I64.max := by
          rw [IScalar.val_mod_pow_greater_numBits .I128 core.num.I64.MAX (by decide)]
          simp [core.num.I64.MAX, I64.rMax, I64.max_eq]
        apply spec_bind (Pₘ := fun i => i.val = I64.max)
        · simp only [lift, spec_ok, hmc]
        · intro i hi
          step as ⟨mq, hmq⟩
          rw [hmq, hi]
      apply spec_bind hminq_spec
      intro minq hminq
      split
      · rename_i hlt
        simp only [spec_ok]; left; scalar_tac
      · rename_i hge
        apply spec_bind hmaxq_spec
        intro maxq hmaxq
        split
        · rename_i hgt
          simp only [spec_ok]; right; scalar_tac
        · rename_i hle
          have hq_lo_b : I64.min.tdiv 100 ≤ q.val := by scalar_tac
          have hq_hi_b : q.val ≤ I64.max.tdiv 100 := by scalar_tac
          have hmin_eq : I64.min.tdiv 100 = -92233720368547758 := by rw [I64.min_eq]; decide
          have hmax_eq : I64.max.tdiv 100 = 92233720368547758 := by rw [I64.max_eq]; decide
          have hmin128_eq := I128.min_eq
          have hmax128_eq := I128.max_eq
          have hi3_lo64 : -9223372036854775808 ≤ q.val * 100 := by omega
          have hi3_hi64 : q.val * 100 ≤ 9223372036854775807 := by omega
          have hi3_lo128 : I128.min ≤ q.val * 100 := by omega
          have hi3_hi128 : q.val * 100 ≤ I128.max := by omega
          step as ⟨i3, hi3⟩
          apply spec_bind (Pₘ := fun i4 => i4.val = i3.val)
          · simp only [lift, spec_ok]
            apply IScalar.val_mod_pow_inBounds
            · rw [hi3]; change -2 ^ 63 ≤ q.val * 100; omega
            · rw [hi3]; change q.val * 100 < 2 ^ 63; omega
          · intro i4 hi4
            simp only [spec_ok]
            refine ⟨?_, ?_, ?_, ?_⟩
            · rw [hi4, hi3, hq_val]
            · rw [hi4, hi3, hq_val]; omega
            · rw [← hq_val]; exact hq_lo_b
            · rw [← hq_val]; exact hq_hi_b
    apply spec_bind (Pₘ := fun q =>
        q.val = (if (cents.val * rate.den.val).tmod (rate.num.val * 100) > 0
                 then (cents.val * rate.den.val).tdiv (rate.num.val * 100) + 1
                 else (cents.val * rate.den.val).tdiv (rate.num.val * 100)))
    · split
      · rename_i hr_pos
        have hq0_lt_max : q0.val < I128.max := by
          have hdiv_eq : d.val * q0.val + r0.val = prod.val := by
            rw [hq0, hr0]; exact Int.mul_tdiv_add_tmod prod.val d.val
          have hd_ge_100 : 100 ≤ d.val := by omega
          have hprod_le : prod.val ≤ I128.max := by rw [hprod_eq]; exact hn_hi
          have hr0_pos : 0 < r0.val := by scalar_tac
          have hmax128_eq := I128.max_eq
          by_contra hnotlt
          have hge_m : I128.max ≤ q0.val := by omega
          have : 100 * I128.max ≤ d.val * q0.val := by
            have := Int.mul_le_mul hd_ge_100 hge_m (by rw [hmax128_eq]; decide) (by omega)
            exact this
          omega
        have hq0_ge_min : I128.min ≤ q0.val + 1 := by scalar_tac
        step as ⟨q, hq⟩
        have hr_cond : (cents.val * rate.den.val).tmod (rate.num.val * 100) > 0 := by
          rw [← hprod_eq, ← hd, ← hr0]; scalar_tac
        simp only [hr_cond, ↓reduceIte]
        rw [hq, hq0, hprod_eq, hd]
      · rename_i hr_np
        simp only [spec_ok]
        have hr_cond : ¬ ((cents.val * rate.den.val).tmod (rate.num.val * 100) > 0) := by
          rw [← hprod_eq, ← hd, ← hr0]; scalar_tac
        simp only [hr_cond, ↓reduceIte]
        rw [hq0, hprod_eq, hd]
    · intro q hq_val
      exact hq_spec q hq_val

/-- `clamp_unit_rate` is total on all `ExactRate` values. -/
@[step]
theorem clamp_unit_rate_spec (rate : ExactRate) :
    clamp_unit_rate rate ⦃ r =>
      if rate.num.val ≤ 0 then r = ExactRate.ZERO
      else if rate.num.val ≥ rate.den.val then r = ExactRate.ONE
      else r = rate ⦄ := by
  unfold clamp_unit_rate
  split
  · rename_i hle
    have hle' : rate.num.val ≤ 0 := by scalar_tac
    simp [hle']
  · rename_i hgt
    have hgt' : ¬ rate.num.val ≤ 0 := by scalar_tac
    split
    · rename_i hge
      have hge' : rate.num.val ≥ rate.den.val := by scalar_tac
      simp [hge']
    · rename_i hlt
      have hlt' : ¬ rate.num.val ≥ rate.den.val := by scalar_tac
      simp [hlt']

/-- Corollary: for any positive-denominator rate, `clamp_unit_rate` returns a rate in `[0, 1]`. -/
theorem clamp_unit_rate_bounds (rate : ExactRate) (hden : 0 < rate.den.val) :
    clamp_unit_rate rate ⦃ r =>
      0 ≤ r.num.val ∧ r.num.val ≤ r.den.val ∧ 0 < r.den.val ⦄ := by
  apply spec_mono (clamp_unit_rate_spec rate)
  intro r hr
  by_cases h1 : rate.num.val ≤ 0
  · simp [h1] at hr; subst hr
    simp [ExactRate.ZERO]
  · by_cases h2 : rate.num.val ≥ rate.den.val
    · simp [h1, h2] at hr; subst hr
      simp [ExactRate.ONE]
    · simp [h1, h2] at hr; subst hr
      omega

@[step]
theorem cmp_rates_spec (a b : ExactRate)
    (hlhs_lo : I128.min ≤ a.num.val * b.den.val)
    (hlhs_hi : a.num.val * b.den.val ≤ I128.max)
    (hrhs_lo : I128.min ≤ b.num.val * a.den.val)
    (hrhs_hi : b.num.val * a.den.val ≤ I128.max) :
    cmp_rates a b ⦃ c =>
      c.val = if a.num.val * b.den.val < b.num.val * a.den.val then -1
              else if a.num.val * b.den.val > b.num.val * a.den.val then 1
              else 0 ⦄ := by
  unfold cmp_rates
  step as ⟨lhs, hlhs⟩
  step as ⟨rhs, hrhs⟩
  split
  · rename_i hlt
    have hlt' : a.num.val * b.den.val < b.num.val * a.den.val := by scalar_tac
    simp [hlt']
  · rename_i hge
    have hge' : ¬ a.num.val * b.den.val < b.num.val * a.den.val := by scalar_tac
    split
    · rename_i hgt
      have hgt' : a.num.val * b.den.val > b.num.val * a.den.val := by scalar_tac
      simp [hgt']
    · rename_i hle
      have hle' : ¬ a.num.val * b.den.val > b.num.val * a.den.val := by scalar_tac
      simp [hle']

/-- Helper: `10^k ≤ I128.max` for all `k ≤ 38`. -/
private theorem pow10_le_i128_max (k : Nat) (hk : k ≤ 38) : (10 ^ k : Int) ≤ I128.max := by
  have h1 : 10 ^ k ≤ 10 ^ 38 := Nat.pow_le_pow_right (by omega : 0 < 10) hk
  rw [I128.max_eq]
  have h2 : (10 ^ k : Int) ≤ ((10 ^ 38 : Nat) : Int) := by exact_mod_cast h1
  have h3 : ((10 ^ 38 : Nat) : Int) ≤ 170141183460469231731687303715884105727 := by decide
  omega

/-- Loop proof: `pow10_i128` is panic-free for `places ≤ 38` and computes `10 ^ places`. -/
@[step]
theorem pow10_i128_spec (places : Std.U32) (hplaces : places.val ≤ 38) :
    pow10_i128 places ⦃ y => y.val = (10 ^ places.val : Int) ⦄ := by
  unfold pow10_i128 pow10_i128_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Std.I128 × Std.U32) => places.val - p.2.val)
    (inv := fun (p : Std.I128 × Std.U32) =>
      p.2.val ≤ places.val ∧ p.1.val = (10 ^ p.2.val : Int))
  · rintro ⟨acc, i⟩ ⟨hi_le, hacc⟩
    dsimp only at hi_le hacc
    unfold pow10_i128_loop.body
    dsimp only
    split
    · rename_i hlt
      have hlt' : i.val < places.val := by scalar_tac
      have hpow_hi : acc.val * 10 ≤ I128.max := by
        rw [hacc, ← pow_succ]
        exact pow10_le_i128_max (i.val + 1) (by omega)
      have hpow_lo : I128.min ≤ acc.val * 10 := by
        have hpos : (0 : Int) ≤ (10 ^ i.val : Int) := by
          have : (0 : Nat) ≤ 10 ^ i.val := Nat.zero_le _
          exact_mod_cast this
        rw [hacc, I128.min_eq]; omega
      step as ⟨acc1, hacc1⟩
      have hi1_hi : i.val + 1 ≤ U32.max := by rw [U32.max_eq]; omega
      step as ⟨i1, hi1⟩
      refine ⟨by omega, ?_, by omega⟩
      rw [hacc1, hacc, hi1, pow_succ]
    · rename_i hge
      have heq : i.val = places.val := by scalar_tac
      simp only [spec_ok]
      rw [hacc, heq]
  · simp

/-- Loop proof: `gcd_u128` is total on all `(u128, u128)` pairs and computes `Nat.gcd`. -/
@[step]
theorem gcd_u128_spec (a b : Std.U128) :
    gcd_u128 a b ⦃ g => g.val = Nat.gcd a.val b.val ⦄ := by
  unfold gcd_u128 gcd_u128_loop
  apply loop.spec_decr_nat
    (measure := fun (p : Std.U128 × Std.U128) => p.2.val)
    (inv := fun (p : Std.U128 × Std.U128) => Nat.gcd p.1.val p.2.val = Nat.gcd a.val b.val)
  · rintro ⟨x, y⟩ hinv
    dsimp only at hinv
    unfold gcd_u128_loop.body
    dsimp only
    split
    · rename_i hnz
      have hnz' : y.val ≠ 0 := by scalar_tac
      step as ⟨r, hr⟩
      refine ⟨?_, ?_⟩
      · rw [hr, Nat.gcd_comm, ← Nat.gcd_rec, Nat.gcd_comm]
        exact hinv
      · rw [hr]; exact Nat.mod_lt x.val (Nat.pos_of_ne_zero hnz')
    · rename_i hz
      have hz' : y.val = 0 := by scalar_tac
      simp only [spec_ok]
      rw [hz', Nat.gcd_zero_right] at hinv
      exact hinv
  · rfl

end T4AAeneas
