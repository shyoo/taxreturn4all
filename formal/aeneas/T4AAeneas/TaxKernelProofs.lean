import Aeneas
import T4aMoneyCore
import T4aTaxKernel.Types
import T4aTaxKernel.FunsExternal
import T4aTaxKernel.Funs
import T4AAeneas.MoneyProofs

open Aeneas Std Result t4a_tax_kernel
open Aeneas.Std.WP

namespace T4AAeneas.TaxKernel

/-!
# Code-Linked Phase 2B Proofs for `t4a-tax-kernel`

The proofs reason about the **Aeneas-extracted Lean 4 definitions** of `t4a-tax-kernel`
and the `t4a-money-core` operations it shares with state worksheets. `FunsExternal.lean`
connects the extracted kernel to the Phase 1B `MoneyProofs` theorems.
-/

/-! ## 1. `@[step]` Bridge Lemmas (`t4a_tax_kernel.t4a_money_core.*` → `MoneyProofs`) -/

@[step]
theorem tk_non_negative_cents_spec (cents : Std.I64) :
    t4a_tax_kernel.t4a_money_core.non_negative_cents cents ⦃ y =>
      y.val = max 0 cents.val ∧ 0 ≤ y.val ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.non_negative_cents
  exact T4AAeneas.non_negative_cents_spec cents

@[step]
theorem tk_abs_i64_spec (x : Std.I64) (h : I64.min < x.val) :
    t4a_tax_kernel.t4a_money_core.abs_i64 x ⦃ y =>
      y.val = (if x.val < 0 then -x.val else x.val) ∧ 0 ≤ y.val ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.abs_i64
  exact T4AAeneas.abs_i64_spec x h

@[step]
theorem tk_round_dollars_cents_spec (cents : Std.I64)
    (hlo : I64.min + 100 ≤ cents.val) (hhi : cents.val ≤ I64.max - 100) :
    t4a_tax_kernel.t4a_money_core.round_dollars_cents cents ⦃ y =>
      y.val = T4AAeneas.roundDollarsSpec cents.val ∧ y.val % 100 = 0 ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.round_dollars_cents
  exact T4AAeneas.round_dollars_cents_spec cents hlo hhi

@[step]
theorem tk_mul_rate_cents_spec (cents : Std.I64) (rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hprod_lo : I128.min ≤ cents.val * rate.num.val)
    (hprod_hi : cents.val * rate.num.val ≤ I128.max)
    (hden_nz : rate.den.val ≠ 0)
    (h_no_ovf : ¬ (cents.val * rate.num.val = I128.min ∧ rate.den.val = -1))
    (hden_gt_min : I128.min < rate.den.val)
    (hden_double : 2 * (if rate.den.val < 0 then -rate.den.val else rate.den.val) ≤ I128.max)
    (hres_lo : I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val)
    (hres_hi : T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val ≤ I64.max) :
    t4a_tax_kernel.t4a_money_core.mul_rate_cents cents rate ⦃ y =>
      y.val = T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) rate.den.val ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.mul_rate_cents
  exact T4AAeneas.mul_rate_cents_spec cents (toCoreRate rate)
    hprod_lo hprod_hi hden_nz h_no_ovf hden_gt_min hden_double hres_lo hres_hi

@[step]
theorem tk_mul_rate_dollars_cents_spec (cents : Std.I64)
    (rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hden100_lo : I128.min ≤ rate.den.val * 100)
    (hden100_hi : rate.den.val * 100 ≤ I128.max)
    (hprod_lo : I128.min ≤ cents.val * rate.num.val)
    (hprod_hi : cents.val * rate.num.val ≤ I128.max)
    (hden_nz : rate.den.val ≠ 0)
    (hden_gt_min : I128.min < rate.den.val * 100)
    (hden_double :
      2 * (if rate.den.val * 100 < 0 then -(rate.den.val * 100) else rate.den.val * 100) ≤ I128.max)
    (hres_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100)
    (hres_hi :
      T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100 ≤ I64.max) :
    t4a_tax_kernel.t4a_money_core.mul_rate_dollars_cents cents rate ⦃ y =>
      y.val = T4AAeneas.divRoundHalfAwaySpec (cents.val * rate.num.val) (rate.den.val * 100) * 100 ∧
      y.val % 100 = 0 ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.mul_rate_dollars_cents
  exact T4AAeneas.mul_rate_dollars_cents_spec cents (toCoreRate rate)
    hden100_lo hden100_hi hprod_lo hprod_hi hden_nz hden_gt_min hden_double hres_lo hres_hi

@[step]
theorem tk_exact_rate_zero_spec :
    t4a_tax_kernel.t4a_money_core.ExactRate.ZERO ⦃ r => r.num.val = 0 ∧ r.den.val = 1 ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.ExactRate.ZERO
  simp [spec_ok, _root_.t4a_money_core.ExactRate.ZERO]

@[step]
theorem tk_exact_rate_one_spec :
    t4a_tax_kernel.t4a_money_core.ExactRate.ONE ⦃ r => r.num.val = 1 ∧ r.den.val = 1 ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.ExactRate.ONE
  simp [spec_ok, _root_.t4a_money_core.ExactRate.ONE]

@[step]
theorem tk_cmp_rates_spec (a b : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hlhs_lo : I128.min ≤ a.num.val * b.den.val)
    (hlhs_hi : a.num.val * b.den.val ≤ I128.max)
    (hrhs_lo : I128.min ≤ b.num.val * a.den.val)
    (hrhs_hi : b.num.val * a.den.val ≤ I128.max) :
    t4a_tax_kernel.t4a_money_core.cmp_rates a b ⦃ c =>
      c.val = if a.num.val * b.den.val < b.num.val * a.den.val then -1
              else if a.num.val * b.den.val > b.num.val * a.den.val then 1
              else 0 ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.cmp_rates
  exact T4AAeneas.cmp_rates_spec (toCoreRate a) (toCoreRate b) hlhs_lo hlhs_hi hrhs_lo hrhs_hi

@[step]
theorem tk_clamp_unit_rate_spec (rate : t4a_tax_kernel.t4a_money_core.ExactRate) :
    t4a_tax_kernel.t4a_money_core.clamp_unit_rate rate ⦃ r =>
      if rate.num.val ≤ 0 then r.num.val = 0 ∧ r.den.val = 1
      else if rate.num.val ≥ rate.den.val then r.num.val = 1 ∧ r.den.val = 1
      else r = rate ⦄ := by
  unfold t4a_tax_kernel.t4a_money_core.clamp_unit_rate
  apply spec_bind (T4AAeneas.clamp_unit_rate_spec (toCoreRate rate))
  intro r hr
  simp only [spec_ok]
  split_ifs at hr ⊢
  · subst hr; simp [_root_.t4a_money_core.ExactRate.ZERO]
  · subst hr; simp [_root_.t4a_money_core.ExactRate.ONE]
  · subst hr; rfl

/-! ## 2. Core Scalar Helpers (`lib.rs`) -/

@[step]
theorem min_i64_spec (a b : Std.I64) :
    min_i64 a b ⦃ y => y.val = min a.val b.val ∧ y.val ≤ a.val ∧ y.val ≤ b.val ⦄ := by
  unfold min_i64
  split
  · rename_i hlt; simp only [spec_ok]; scalar_tac
  · rename_i hge; simp only [spec_ok]; scalar_tac

@[step]
theorem max_i64_spec (a b : Std.I64) :
    max_i64 a b ⦃ y => y.val = max a.val b.val ∧ a.val ≤ y.val ∧ b.val ≤ y.val ⦄ := by
  unfold max_i64
  split
  · rename_i hgt; simp only [spec_ok]; scalar_tac
  · rename_i hle; simp only [spec_ok]; scalar_tac

@[step]
theorem min_u32_spec (a b : Std.U32) :
    min_u32 a b ⦃ y => y.val = min a.val b.val ∧ y.val ≤ a.val ∧ y.val ≤ b.val ⦄ := by
  unfold min_u32
  split
  · rename_i hlt; simp only [spec_ok]; scalar_tac
  · rename_i hge; simp only [spec_ok]; scalar_tac

/-! ## 3. Progressive Brackets & Flat Tax (`brackets.rs`) -/

theorem eval_flat_tax_nonpos (taxable_cents : Std.I64)
    (rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hnp : taxable_cents.val ≤ 0)
    (hden_nz : rate.den.val ≠ 0)
    (hden_gt_min : I128.min < rate.den.val)
    (hden_double : 2 * (if rate.den.val < 0 then -rate.den.val else rate.den.val) ≤ I128.max) :
    brackets.eval_flat_tax taxable_cents rate ⦃ y => y.val = 0 ⦄ := by
  unfold brackets.eval_flat_tax
  step as ⟨base, hbase, _⟩
  have hbase_zero : base.val = 0 := by omega
  have hprod_zero : base.val * rate.num.val = 0 := by rw [hbase_zero]; simp
  have hdiv_zero : T4AAeneas.divRoundHalfAwaySpec (base.val * rate.num.val) rate.den.val = 0 := by
    rw [hprod_zero]; exact T4AAeneas.divRoundHalfAwaySpec_zero rate.den.val hden_nz
  have hi128_min := I128.min_eq
  have hi128_max := I128.max_eq
  have hi64_min := I64.min_eq
  have hi64_max := I64.max_eq
  step as ⟨raw, hraw⟩
  step as ⟨res, hres, _⟩
  omega

theorem eval_flat_tax_spec (taxable_cents : Std.I64)
    (rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hprod_lo : I128.min ≤ max 0 taxable_cents.val * rate.num.val)
    (hprod_hi : max 0 taxable_cents.val * rate.num.val ≤ I128.max)
    (hden_nz : rate.den.val ≠ 0)
    (h_no_ovf : ¬ (max 0 taxable_cents.val * rate.num.val = I128.min ∧ rate.den.val = -1))
    (hden_gt_min : I128.min < rate.den.val)
    (hden_double : 2 * (if rate.den.val < 0 then -rate.den.val else rate.den.val) ≤ I128.max)
    (hres_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (max 0 taxable_cents.val * rate.num.val) rate.den.val)
    (hres_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 taxable_cents.val * rate.num.val) rate.den.val ≤ I64.max) :
    brackets.eval_flat_tax taxable_cents rate ⦃ y =>
      y.val = max 0 (T4AAeneas.divRoundHalfAwaySpec (max 0 taxable_cents.val * rate.num.val) rate.den.val) ∧
      0 ≤ y.val ⦄ := by
  unfold brackets.eval_flat_tax
  step as ⟨base, hbase, _⟩
  step as ⟨raw, hraw⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hraw, hbase], hres_nn⟩

/-- Total guard: `eval_brackets_sorted` immediately returns `0` for non-positive taxable income. -/
theorem eval_brackets_sorted_nonpos (taxable_cents : Std.I64)
    (rows : Aeneas.Std.Slice brackets.BracketRow)
    (hnp : taxable_cents.val ≤ 0) :
    brackets.eval_brackets_sorted taxable_cents rows = ok 0#i64 := by
  unfold brackets.eval_brackets_sorted
  have hle : taxable_cents ≤ 0#i64 := by scalar_tac
  simp [hle]

/-- Loop termination: an empty bracket schedule always yields `0`. -/
theorem eval_brackets_sorted_empty (taxable_cents : Std.I64)
    (rows : Aeneas.Std.Slice brackets.BracketRow)
    (hempty : rows.val.length = 0) :
    brackets.eval_brackets_sorted taxable_cents rows ⦃ y => y.val = 0 ⦄ := by
  unfold brackets.eval_brackets_sorted
  split
  · simp [spec_ok]
  · unfold brackets.eval_brackets_sorted_loop
    have hlen_zero : (Aeneas.Std.Slice.len rows).val = 0 := by
      rw [Aeneas.Std.Slice.len_val]; exact hempty
    have hloop :
        loop
          (fun (total1, i1) =>
            brackets.eval_brackets_sorted_loop.body taxable_cents rows (Aeneas.Std.Slice.len rows)
              total1 i1)
          (0#i64, 0#usize) ⦃ total => total.val = 0 ⦄ := by
      apply loop.spec_decr_nat
        (measure := fun (p : Std.I64 × Std.Usize) => (Aeneas.Std.Slice.len rows).val - p.2.val)
        (inv := fun (p : Std.I64 × Std.Usize) => p.1.val = 0 ∧ p.2.val = 0)
      · rintro ⟨total, i⟩ ⟨htot, hi⟩
        unfold brackets.eval_brackets_sorted_loop.body
        dsimp only
        have hnot_lt : ¬ (i < Aeneas.Std.Slice.len rows) := by scalar_tac
        simp only [hnot_lt, ↓reduceIte, spec_ok]
        exact htot
      · exact ⟨rfl, rfl⟩
    apply spec_bind hloop
    intro total htotal
    step as ⟨res, hres, _⟩
    omega

/-- Exact 1-bracket loop proof: `eval_brackets_sorted` terminates in at most 1 iteration
    and equals `max 0 (mul_rate_cents (max 0 (taxable - over)) rate)` when `taxable > 0`. -/
theorem eval_brackets_sorted_single_bracket (taxable_cents : Std.I64)
    (rows : Aeneas.Std.Slice brackets.BracketRow) (row0 : brackets.BracketRow)
    (hlen : rows.val.length = 1)
    (hrow0 : rows.val[0]? = some row0)
    (hsub_lo : I64.min ≤ taxable_cents.val - row0.over_cents.val)
    (hsub_hi : taxable_cents.val - row0.over_cents.val ≤ I64.max)
    (hprod_lo : I128.min ≤ max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val)
    (hprod_hi : max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val ≤ I128.max)
    (hden_nz : row0.rate.den.val ≠ 0)
    (h_no_ovf :
      ¬ (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val = I128.min ∧
         row0.rate.den.val = -1))
    (hden_gt_min : I128.min < row0.rate.den.val)
    (hden_double :
      2 * (if row0.rate.den.val < 0 then -row0.rate.den.val else row0.rate.den.val) ≤ I128.max)
    (hres_lo :
      I64.min ≤
        T4AAeneas.divRoundHalfAwaySpec
          (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val) row0.rate.den.val)
    (hres_hi :
      T4AAeneas.divRoundHalfAwaySpec
        (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val) row0.rate.den.val ≤ I64.max) :
    brackets.eval_brackets_sorted taxable_cents rows ⦃ y =>
      y.val =
        (if taxable_cents.val ≤ 0 ∨ taxable_cents.val ≤ row0.over_cents.val then 0
         else max 0
           (T4AAeneas.divRoundHalfAwaySpec
             (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val)
             row0.rate.den.val)) ∧
      0 ≤ y.val ⦄ := by
  unfold brackets.eval_brackets_sorted
  split
  · rename_i hnp
    have hnp' : taxable_cents.val ≤ 0 := by scalar_tac
    simp [spec_ok, hnp']
  · rename_i hpos
    have hpos' : ¬ (taxable_cents.val ≤ 0) := by scalar_tac
    let expected : Int :=
      if taxable_cents.val ≤ row0.over_cents.val then 0
      else T4AAeneas.divRoundHalfAwaySpec
        (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val) row0.rate.den.val
    unfold brackets.eval_brackets_sorted_loop
    have hlen_one : (Aeneas.Std.Slice.len rows).val = 1 := by
      rw [Aeneas.Std.Slice.len_val]; exact hlen
    have hloop :
        loop
          (fun (total1, i1) =>
            brackets.eval_brackets_sorted_loop.body taxable_cents rows (Aeneas.Std.Slice.len rows)
              total1 i1)
          (0#i64, 0#usize) ⦃ total => total.val = expected ⦄ := by
      apply loop.spec_decr_nat
        (measure := fun (p : Std.I64 × Std.Usize) => (Aeneas.Std.Slice.len rows).val - p.2.val)
        (inv := fun (p : Std.I64 × Std.Usize) =>
          (p.2.val = 0 ∧ p.1.val = 0) ∨ (p.2.val = 1 ∧ p.1.val = expected))
      · rintro ⟨total, i⟩ hinv
        dsimp only at hinv
        unfold brackets.eval_brackets_sorted_loop.body
        dsimp only
        rcases hinv with ⟨hi0, htot0⟩ | ⟨hi1, htot1⟩
        · have hilt : i < Aeneas.Std.Slice.len rows := by scalar_tac
          simp only [hilt, ↓reduceIte]
          have hidx_ok : Aeneas.Std.Slice.index_usize rows i = ok row0 := by
            unfold Aeneas.Std.Slice.index_usize
            simp [hi0, hrow0]
          rw [hidx_ok]
          change spec (Std.bind (ok row0) _) _
          apply spec_bind (Pₘ := fun r => r = row0)
          · simp [spec_ok]
          · intro r hr; rw [hr]
            split
            · rename_i hle_over
              have hle' : taxable_cents.val ≤ row0.over_cents.val := by scalar_tac
              simp only [spec_ok, expected, hle', ↓reduceIte]
              exact htot0
            · rename_i hgt_over
              have hgt' : ¬ (taxable_cents.val ≤ row0.over_cents.val) := by scalar_tac
              have hi1_hi : i.val + 1 ≤ Usize.max := by scalar_tac
              step as ⟨i1, hi1⟩
              have hnot_lt_len : ¬ (i1 < Aeneas.Std.Slice.len rows) := by scalar_tac
              simp only [hnot_lt_len, ↓reduceIte]
              step as ⟨diff, hdiff⟩
              step as ⟨slice, hslice, _⟩
              step as ⟨tax_slice, htax_slice⟩
              have hslice_eq : slice.val = max 0 (taxable_cents.val - row0.over_cents.val) := by
                rw [hslice, hdiff]
              have htax_eq : tax_slice.val =
                  T4AAeneas.divRoundHalfAwaySpec
                    (max 0 (taxable_cents.val - row0.over_cents.val) * row0.rate.num.val)
                    row0.rate.den.val := by
                rw [htax_slice, hslice_eq]
              have hadd_lo : I64.min ≤ total.val + tax_slice.val := by rw [htot0, htax_eq]; omega
              have hadd_hi : total.val + tax_slice.val ≤ I64.max := by rw [htot0, htax_eq]; omega
              step as ⟨total1, htotal1⟩
              refine ⟨Or.inr ⟨by omega, ?_⟩, by omega⟩
              simp only [expected, hgt', ↓reduceIte]
              rw [htotal1, htot0, htax_eq]; omega
        · have hnot_lt : ¬ (i < Aeneas.Std.Slice.len rows) := by scalar_tac
          simp only [hnot_lt, ↓reduceIte, spec_ok]
          exact htot1
      · exact Or.inl ⟨rfl, rfl⟩
    apply spec_bind hloop
    intro total htotal
    step as ⟨res, hres, hres_nn⟩
    refine ⟨?_, hres_nn⟩
    rw [hres, htotal]
    by_cases hle : taxable_cents.val ≤ row0.over_cents.val
    · simp [hpos', hle, expected]
    · simp [hpos', hle, expected]

/-! ## 4. Form 8959 Additional Medicare Tax (`f8959.rs`) -/

/-- Exact predicate for detecting a W-2 with blank Box 5 (`≤ 0`) and positive Box 6 (`> 0`). -/
@[step]
theorem w2_has_blank_box5_with_box6_spec (row : f8959.W2MedicareRow) :
    f8959.w2_has_blank_box5_with_box6 row ⦃ b =>
      b = (decide (row.box6_withheld_cents.val > 0) && decide (row.box5_wages_cents.val ≤ 0)) ⦄ := by
  unfold f8959.w2_has_blank_box5_with_box6
  split
  · rename_i hpos
    have hpos' : row.box6_withheld_cents.val > 0 := by scalar_tac
    simp only [spec_ok, hpos', decide_true, Bool.true_and]
    by_cases h5 : row.box5_wages_cents.val ≤ 0
    · have hb : row.box5_wages_cents ≤ 0#i64 := by scalar_tac
      simp [hb, h5]
    · have hb : ¬ (row.box5_wages_cents ≤ 0#i64) := by scalar_tac
      simp [hb, h5]
  · rename_i hnp
    have hnp' : ¬ (row.box6_withheld_cents.val > 0) := by scalar_tac
    simp only [spec_ok, hnp', decide_false, Bool.false_and]

/-- Exact IRS Form 8959 Part I+II formula, whole-dollar rounding, non-negativity, and
    overflow-freedom directly on extracted Rust code. -/
theorem compute_f8959_part1_2_tax_spec
    (medicare_wages_cents se_net_earnings_cents threshold_cents : Std.I64)
    (addl_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (h_sub1_lo : I64.min ≤ medicare_wages_cents.val - threshold_cents.val)
    (h_sub1_hi : medicare_wages_cents.val - threshold_cents.val ≤ I64.max)
    (h_sub2_lo : I64.min ≤ threshold_cents.val - medicare_wages_cents.val)
    (h_sub2_hi : threshold_cents.val - medicare_wages_cents.val ≤ I64.max)
    (h_sub3_lo :
      I64.min ≤ se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val))
    (h_sub3_hi :
      se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val) ≤ I64.max)
    (h_sum_hi :
      max 0 (medicare_wages_cents.val - threshold_cents.val) +
      max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val))
      ≤ I64.max)
    (hprod_lo :
      I128.min ≤
        (max 0 (medicare_wages_cents.val - threshold_cents.val) +
         max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)))
        * addl_rate.num.val)
    (hprod_hi :
      (max 0 (medicare_wages_cents.val - threshold_cents.val) +
       max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)))
      * addl_rate.num.val ≤ I128.max)
    (hden_nz : addl_rate.den.val ≠ 0)
    (h_no_ovf :
      ¬ ((max 0 (medicare_wages_cents.val - threshold_cents.val) +
          max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)))
         * addl_rate.num.val = I128.min ∧ addl_rate.den.val = -1))
    (hden_gt_min : I128.min < addl_rate.den.val)
    (hden_double :
      2 * (if addl_rate.den.val < 0 then -addl_rate.den.val else addl_rate.den.val) ≤ I128.max)
    (hraw_lo :
      I64.min + 100 ≤
        T4AAeneas.divRoundHalfAwaySpec
          ((max 0 (medicare_wages_cents.val - threshold_cents.val) +
            max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)))
           * addl_rate.num.val) addl_rate.den.val)
    (hraw_hi :
      T4AAeneas.divRoundHalfAwaySpec
        ((max 0 (medicare_wages_cents.val - threshold_cents.val) +
          max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)))
         * addl_rate.num.val) addl_rate.den.val ≤ I64.max - 100) :
    f8959.compute_f8959_part1_2_tax medicare_wages_cents se_net_earnings_cents threshold_cents addl_rate ⦃ y =>
      let w_ex := max 0 (medicare_wages_cents.val - threshold_cents.val)
      let rem := max 0 (threshold_cents.val - medicare_wages_cents.val)
      let se_ex := max 0 (se_net_earnings_cents.val - rem)
      y.val = T4AAeneas.roundDollarsSpec
        (T4AAeneas.divRoundHalfAwaySpec ((w_ex + se_ex) * addl_rate.num.val) addl_rate.den.val) ∧
      y.val % 100 = 0 ⦄ := by
  unfold f8959.compute_f8959_part1_2_tax
  step as ⟨i, hi⟩
  step as ⟨w_ex, hw_ex, _⟩
  step as ⟨i1, hi1⟩
  step as ⟨rem, hrem, _⟩
  step as ⟨i2, hi2⟩
  step as ⟨se_ex, hse_ex, _⟩
  have hsum_lo : I64.min ≤ w_ex.val + se_ex.val := by rw [I64.min_eq]; omega
  step as ⟨i3, hi3⟩
  have hi3_eq :
      i3.val =
        max 0 (medicare_wages_cents.val - threshold_cents.val) +
        max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)) := by
    omega
  step as ⟨i4, hi4⟩
  step as ⟨res, hres, hmod⟩
  refine ⟨?_, hmod⟩
  rw [hres, hi4, hi3_eq]

/-- When combined Medicare wages and SE net earnings do not exceed the threshold, Additional
    Medicare Tax is exactly `$0`. -/
theorem compute_f8959_part1_2_tax_zero_below_threshold
    (medicare_wages_cents se_net_earnings_cents threshold_cents : Std.I64)
    (addl_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hbelow : medicare_wages_cents.val + se_net_earnings_cents.val ≤ threshold_cents.val)
    (hse_nn : 0 ≤ se_net_earnings_cents.val)
    (h_sub1_lo : I64.min ≤ medicare_wages_cents.val - threshold_cents.val)
    (h_sub1_hi : medicare_wages_cents.val - threshold_cents.val ≤ I64.max)
    (h_sub2_lo : I64.min ≤ threshold_cents.val - medicare_wages_cents.val)
    (h_sub2_hi : threshold_cents.val - medicare_wages_cents.val ≤ I64.max)
    (hden_nz : addl_rate.den.val ≠ 0)
    (hden_gt_min : I128.min < addl_rate.den.val)
    (hden_double :
      2 * (if addl_rate.den.val < 0 then -addl_rate.den.val else addl_rate.den.val) ≤ I128.max) :
    f8959.compute_f8959_part1_2_tax medicare_wages_cents se_net_earnings_cents threshold_cents addl_rate ⦃ y =>
      y.val = 0 ⦄ := by
  have hw_ex_z : max 0 (medicare_wages_cents.val - threshold_cents.val) = 0 := by omega
  have hrem_eq : max 0 (threshold_cents.val - medicare_wages_cents.val) =
      threshold_cents.val - medicare_wages_cents.val := by omega
  have hse_ex_z :
      max 0 (se_net_earnings_cents.val - max 0 (threshold_cents.val - medicare_wages_cents.val)) = 0 := by
    omega
  have hi64_min := I64.min_eq
  have hi64_max := I64.max_eq
  have hi128_min := I128.min_eq
  have hi128_max := I128.max_eq
  have hdiv_z : T4AAeneas.divRoundHalfAwaySpec 0 addl_rate.den.val = 0 :=
    T4AAeneas.divRoundHalfAwaySpec_zero addl_rate.den.val hden_nz
  apply spec_mono
    (compute_f8959_part1_2_tax_spec medicare_wages_cents se_net_earnings_cents threshold_cents addl_rate
      h_sub1_lo h_sub1_hi h_sub2_lo h_sub2_hi
      (by omega) (by omega) (by omega)
      (by rw [hw_ex_z, hse_ex_z]; simp; omega)
      (by rw [hw_ex_z, hse_ex_z]; simp; omega)
      hden_nz
      (by rw [hw_ex_z, hse_ex_z]; simp; omega)
      hden_gt_min hden_double
      (by rw [hw_ex_z, hse_ex_z]; simp [hdiv_z]; omega)
      (by rw [hw_ex_z, hse_ex_z]; simp [hdiv_z]; omega))
  intro y ⟨hy, _⟩
  rw [hy, hw_ex_z, hse_ex_z]
  simp [hdiv_z, T4AAeneas.roundDollarsSpec, T4AAeneas.divRoundHalfAwaySpec_zero]

/-- Empty W-2 slice yields `$0` Additional Medicare withholding credit (Form 8959 Line 24). -/
theorem compute_f8959_part5_withholding_empty
    (w2s : Aeneas.Std.Slice f8959.W2MedicareRow)
    (regular_medicare_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hempty : w2s.val.length = 0) :
    f8959.compute_f8959_part5_withholding w2s regular_medicare_rate ⦃ y => y.val = 0 ⦄ := by
  unfold f8959.compute_f8959_part5_withholding f8959.compute_f8959_part5_withholding_loop
  have hlen_zero : (Aeneas.Std.Slice.len w2s).val = 0 := by rw [Aeneas.Std.Slice.len_val]; exact hempty
  have hloop :
      loop
        (fun (total_box51, total_box61, i1) =>
          f8959.compute_f8959_part5_withholding_loop.body w2s total_box51 total_box61 i1)
        (0#i64, 0#i64, 0#usize) ⦃ p => p.1.val = 0 ∧ p.2.val = 0 ⦄ := by
    apply loop.spec_decr_nat
      (measure := fun (p : Std.I64 × Std.I64 × Std.Usize) => (Aeneas.Std.Slice.len w2s).val - p.2.2.val)
      (inv := fun (p : Std.I64 × Std.I64 × Std.Usize) =>
        p.1.val = 0 ∧ p.2.1.val = 0 ∧ p.2.2.val = 0)
    · rintro ⟨b5, b6, i⟩ ⟨hb5, hb6, hi⟩
      unfold f8959.compute_f8959_part5_withholding_loop.body
      dsimp only
      have hnot_lt : ¬ (i < Aeneas.Std.Slice.len w2s) := by scalar_tac
      simp only [hnot_lt, ↓reduceIte, spec_ok]
      exact ⟨hb5, hb6⟩
    · exact ⟨rfl, rfl, rfl⟩
  apply spec_bind hloop
  rintro ⟨b5, b6⟩ ⟨hb5, _⟩
  dsimp only at hb5
  simp [hb5, spec_ok]

/-- Direct proof of the TY2026 Form 8959 Line 24 bug fix on extracted Rust code:
    a W-2 with blank/non-positive Box 5 and any Box 6 withholding yields `$0` phantom credit. -/
theorem compute_f8959_part5_withholding_single_blank_box5
    (w2s : Aeneas.Std.Slice f8959.W2MedicareRow) (row0 : f8959.W2MedicareRow)
    (regular_medicare_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hlen : w2s.val.length = 1)
    (hrow0 : w2s.val[0]? = some row0)
    (hblank5 : row0.box5_wages_cents.val ≤ 0) :
    f8959.compute_f8959_part5_withholding w2s regular_medicare_rate ⦃ y => y.val = 0 ⦄ := by
  unfold f8959.compute_f8959_part5_withholding f8959.compute_f8959_part5_withholding_loop
  have hlen_one : (Aeneas.Std.Slice.len w2s).val = 1 := by rw [Aeneas.Std.Slice.len_val]; exact hlen
  have hloop :
      loop
        (fun (total_box51, total_box61, i1) =>
          f8959.compute_f8959_part5_withholding_loop.body w2s total_box51 total_box61 i1)
        (0#i64, 0#i64, 0#usize) ⦃ p => p.1.val = 0 ∧ p.2.val = 0 ⦄ := by
    apply loop.spec_decr_nat
      (measure := fun (p : Std.I64 × Std.I64 × Std.Usize) => (Aeneas.Std.Slice.len w2s).val - p.2.2.val)
      (inv := fun (p : Std.I64 × Std.I64 × Std.Usize) =>
        p.1.val = 0 ∧ p.2.1.val = 0 ∧ p.2.2.val ≤ 1)
    · rintro ⟨b5, b6, i⟩ ⟨hb5, hb6, hi_le⟩
      dsimp only at hb5 hb6 hi_le
      unfold f8959.compute_f8959_part5_withholding_loop.body
      dsimp only
      by_cases hi0 : i.val = 0
      · have hilt : i < Aeneas.Std.Slice.len w2s := by scalar_tac
        simp only [hilt, ↓reduceIte]
        have hidx_ok : Aeneas.Std.Slice.index_usize w2s i = ok row0 := by
          unfold Aeneas.Std.Slice.index_usize
          simp [hi0, hrow0]
        rw [hidx_ok]
        change spec (Std.bind (ok row0) _) _
        apply spec_bind (Pₘ := fun r => r = row0)
        · simp [spec_ok]
        · intro r hr; rw [hr]
          have hnot_pos : ¬ (row0.box5_wages_cents > 0#i64) := by scalar_tac
          simp only [hnot_pos, ↓reduceIte]
          change spec (Std.bind (ok (b5, b6)) _) _
          apply spec_bind (Pₘ := fun p => p = (b5, b6))
          · simp [spec_ok]
          · rintro ⟨b5', b6'⟩ hp
            injection hp with hb5' hb6'
            rw [hb5', hb6']
            have hi1_hi : i.val + 1 ≤ Usize.max := by scalar_tac
            step as ⟨i1, hi1⟩
            exact ⟨hb5, hb6, by omega, by omega⟩
      · have hnot_lt : ¬ (i < Aeneas.Std.Slice.len w2s) := by scalar_tac
        simp only [hnot_lt, ↓reduceIte, spec_ok]
        exact ⟨hb5, hb6⟩
    · exact ⟨rfl, rfl, by decide⟩
  apply spec_bind hloop
  rintro ⟨b5, b6⟩ ⟨hb5, _⟩
  dsimp only at hb5
  simp [hb5, spec_ok]

/-! ## 5. Itemized Deductions (`itemized.rs`) -/

theorem medical_deduction_cents_spec
    (medical_expenses_cents agi_cents : Std.I64)
    (floor_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hprod_lo : I128.min ≤ max 0 agi_cents.val * floor_rate.num.val)
    (hprod_hi : max 0 agi_cents.val * floor_rate.num.val ≤ I128.max)
    (hden_nz : floor_rate.den.val ≠ 0)
    (h_no_ovf : ¬ (max 0 agi_cents.val * floor_rate.num.val = I128.min ∧ floor_rate.den.val = -1))
    (hden_gt_min : I128.min < floor_rate.den.val)
    (hden_double :
      2 * (if floor_rate.den.val < 0 then -floor_rate.den.val else floor_rate.den.val) ≤ I128.max)
    (_hfloor_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val)
    (hfloor_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val ≤ I64.max)
    (_hsub_lo :
      I64.min ≤
        max 0 medical_expenses_cents.val -
        T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val)
    (hsub_hi :
      max 0 medical_expenses_cents.val -
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val ≤ I64.max) :
    itemized.medical_deduction medical_expenses_cents agi_cents floor_rate false ⦃ y =>
      let floor := T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val
      y.val = max 0 (max 0 medical_expenses_cents.val - floor) ∧ 0 ≤ y.val ⦄ := by
  unfold itemized.medical_deduction
  step as ⟨exp, hexp, _⟩
  step as ⟨agi, hagi, _⟩
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨flr, hflr⟩
  step as ⟨diff, hdiff⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hdiff, hexp, hflr, hagi], hres_nn⟩

theorem medical_deduction_dollars_spec
    (medical_expenses_cents agi_cents : Std.I64)
    (floor_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hden100_lo : I128.min ≤ floor_rate.den.val * 100)
    (hden100_hi : floor_rate.den.val * 100 ≤ I128.max)
    (hprod_lo : I128.min ≤ max 0 agi_cents.val * floor_rate.num.val)
    (hprod_hi : max 0 agi_cents.val * floor_rate.num.val ≤ I128.max)
    (hden_nz : floor_rate.den.val ≠ 0)
    (hden_gt_min : I128.min < floor_rate.den.val * 100)
    (hden_double :
      2 * (if floor_rate.den.val * 100 < 0 then -(floor_rate.den.val * 100) else floor_rate.den.val * 100)
      ≤ I128.max)
    (hfloor_lo :
      I64.min ≤
        T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) (floor_rate.den.val * 100) * 100)
    (hfloor_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) (floor_rate.den.val * 100) * 100
      ≤ I64.max)
    (_hsub_lo :
      I64.min ≤
        max 0 medical_expenses_cents.val -
        T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) (floor_rate.den.val * 100) * 100)
    (hsub_hi :
      max 0 medical_expenses_cents.val -
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) (floor_rate.den.val * 100) * 100
      ≤ I64.max) :
    itemized.medical_deduction medical_expenses_cents agi_cents floor_rate true ⦃ y =>
      let floor :=
        T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) (floor_rate.den.val * 100) * 100
      y.val = max 0 (max 0 medical_expenses_cents.val - floor) ∧ 0 ≤ y.val ⦄ := by
  unfold itemized.medical_deduction
  step as ⟨exp, hexp, _⟩
  step as ⟨agi, hagi, _⟩
  simp only [↓reduceIte]
  step as ⟨flr, hflr, _⟩
  step as ⟨diff, hdiff⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hdiff, hexp, hflr, hagi], hres_nn⟩

theorem medical_deduction_zero_when_below_floor
    (medical_expenses_cents agi_cents : Std.I64)
    (floor_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hprod_lo : I128.min ≤ max 0 agi_cents.val * floor_rate.num.val)
    (hprod_hi : max 0 agi_cents.val * floor_rate.num.val ≤ I128.max)
    (hden_nz : floor_rate.den.val ≠ 0)
    (h_no_ovf : ¬ (max 0 agi_cents.val * floor_rate.num.val = I128.min ∧ floor_rate.den.val = -1))
    (hden_gt_min : I128.min < floor_rate.den.val)
    (hden_double :
      2 * (if floor_rate.den.val < 0 then -floor_rate.den.val else floor_rate.den.val) ≤ I128.max)
    (hfloor_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val)
    (hfloor_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val ≤ I64.max)
    (hbelow :
      max 0 medical_expenses_cents.val ≤
      T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val)
    (hsub_lo :
      I64.min ≤
        max 0 medical_expenses_cents.val -
        T4AAeneas.divRoundHalfAwaySpec (max 0 agi_cents.val * floor_rate.num.val) floor_rate.den.val) :
    itemized.medical_deduction medical_expenses_cents agi_cents floor_rate false ⦃ y => y.val = 0 ⦄ := by
  apply spec_mono
    (medical_deduction_cents_spec medical_expenses_cents agi_cents floor_rate
      hprod_lo hprod_hi hden_nz h_no_ovf hden_gt_min hden_double hfloor_lo hfloor_hi
      hsub_lo (by rw [I64.max_eq] at hfloor_hi ⊢; omega))
  intro y ⟨hy, _⟩
  omega

/-- Total guard: zero/negative disallowed income tax always yields `0`. -/
theorem disallowed_salt_income_tax_zero
    (disallowed_income_tax_cents total_salt_before_cap_cents capped_salt_cents : Std.I64)
    (mode : itemized.SaltDisallowanceModeKernel) (round_dollars : Bool)
    (hnp : disallowed_income_tax_cents.val ≤ 0) :
    itemized.disallowed_salt_income_tax
      disallowed_income_tax_cents total_salt_before_cap_cents capped_salt_cents mode round_dollars
      ⦃ y => y.val = 0 ⦄ := by
  unfold itemized.disallowed_salt_income_tax
  step as ⟨tax, htax, _⟩
  have hz : tax = 0#i64 := by scalar_tac
  rw [hz]; simp only [↓reduceIte, spec_ok]
  rfl

/-- Total spec: `DirectStateIncomeTax` returns `max 0 disallowed_income_tax_cents`. -/
theorem disallowed_salt_income_tax_direct
    (disallowed_income_tax_cents total_salt_before_cap_cents capped_salt_cents : Std.I64)
    (round_dollars : Bool) :
    itemized.disallowed_salt_income_tax
      disallowed_income_tax_cents total_salt_before_cap_cents capped_salt_cents
      itemized.SaltDisallowanceModeKernel.DirectStateIncomeTax round_dollars
      ⦃ y => y.val = max 0 disallowed_income_tax_cents.val ∧ 0 ≤ y.val ⦄ := by
  unfold itemized.disallowed_salt_income_tax
  step as ⟨tax, htax, htax_nn⟩
  split
  · rename_i hz
    have hz' : tax.val = 0 := by rw [hz]; rfl
    simp only [spec_ok]
    exact ⟨by change (0 : Int) = max 0 disallowed_income_tax_cents.val; omega, by decide⟩
  · simp only [spec_ok]; omega

/-! ## 6. Apportionment & Other-State Tax Credit (`apportionment.rs`, `ostc.rs`) -/

theorem prorate_by_ratio_cents_spec
    (amount_cents : Std.I64) (ratio : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hprod_lo : I128.min ≤ max 0 amount_cents.val * ratio.num.val)
    (hprod_hi : max 0 amount_cents.val * ratio.num.val ≤ I128.max)
    (hden_nz : ratio.den.val ≠ 0)
    (h_no_ovf : ¬ (max 0 amount_cents.val * ratio.num.val = I128.min ∧ ratio.den.val = -1))
    (hden_gt_min : I128.min < ratio.den.val)
    (hden_double :
      2 * (if ratio.den.val < 0 then -ratio.den.val else ratio.den.val) ≤ I128.max)
    (hres_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) ratio.den.val)
    (hres_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) ratio.den.val ≤ I64.max) :
    apportionment.prorate_by_ratio amount_cents ratio false ⦃ y =>
      y.val = max 0 (T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) ratio.den.val) ∧
      0 ≤ y.val ⦄ := by
  unfold apportionment.prorate_by_ratio
  step as ⟨base, hbase, _⟩
  simp only [Bool.false_eq_true, ↓reduceIte]
  step as ⟨raw, hraw⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hraw, hbase], hres_nn⟩

theorem prorate_by_ratio_dollars_spec
    (amount_cents : Std.I64) (ratio : t4a_tax_kernel.t4a_money_core.ExactRate)
    (hden100_lo : I128.min ≤ ratio.den.val * 100)
    (hden100_hi : ratio.den.val * 100 ≤ I128.max)
    (hprod_lo : I128.min ≤ max 0 amount_cents.val * ratio.num.val)
    (hprod_hi : max 0 amount_cents.val * ratio.num.val ≤ I128.max)
    (hden_nz : ratio.den.val ≠ 0)
    (hden_gt_min : I128.min < ratio.den.val * 100)
    (hden_double :
      2 * (if ratio.den.val * 100 < 0 then -(ratio.den.val * 100) else ratio.den.val * 100) ≤ I128.max)
    (hres_lo :
      I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) (ratio.den.val * 100) * 100)
    (hres_hi :
      T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) (ratio.den.val * 100) * 100 ≤ I64.max) :
    apportionment.prorate_by_ratio amount_cents ratio true ⦃ y =>
      y.val = max 0
        (T4AAeneas.divRoundHalfAwaySpec (max 0 amount_cents.val * ratio.num.val) (ratio.den.val * 100) * 100) ∧
      0 ≤ y.val ⦄ := by
  unfold apportionment.prorate_by_ratio
  step as ⟨base, hbase, _⟩
  simp only [↓reduceIte]
  step as ⟨raw, hraw, _⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hraw, hbase], hres_nn⟩

/-- Total guard: `eval_proportional_ostc` yields zero credit and zero limit when any of
    other-state qualifying income, home income base, home tax, or other-state tax is `≤ 0`. -/
theorem eval_proportional_ostc_zero_guard
    (other_qualifying_income_cents home_income_base_cents
     home_tax_before_credit_cents other_state_tax_paid_cents : Std.I64)
    (decimal_places : Std.U32) (round_credit_to_dollars : Bool)
    (hz : other_qualifying_income_cents.val ≤ 0 ∨ home_income_base_cents.val ≤ 0 ∨
          home_tax_before_credit_cents.val ≤ 0 ∨ other_state_tax_paid_cents.val ≤ 0) :
    ostc.eval_proportional_ostc
      other_qualifying_income_cents home_income_base_cents
      home_tax_before_credit_cents other_state_tax_paid_cents
      decimal_places round_credit_to_dollars ⦃ out =>
        out.credit_cents.val = 0 ∧ out.home_tax_limit_cents.val = 0 ∧
        out.ratio.num.val = 0 ∧ out.ratio.den.val = 1 ⦄ := by
  unfold ostc.eval_proportional_ostc ostc.eval_proportional_ostc_inner
  step as ⟨base, hbase, _⟩
  step as ⟨home_tax, hhome_tax, _⟩
  step as ⟨other_tax, hother_tax, _⟩
  step as ⟨qi, hqi, _⟩
  step as ⟨qual, hqual, _, _⟩
  by_cases hq0 : qual = 0#i64
  · simp only [hq0, ↓reduceIte]
    step as ⟨er, hnum, hden⟩
    exact ⟨rfl, rfl, hnum, hden⟩
  · simp only [hq0, ↓reduceIte]
    by_cases hh0 : home_tax = 0#i64
    · simp only [hh0, ↓reduceIte]
      step as ⟨er, hnum, hden⟩
      exact ⟨rfl, rfl, hnum, hden⟩
    · simp only [hh0, ↓reduceIte]
      have ho0 : other_tax = 0#i64 := by
        rcases hz with h1 | h2 | h3 | h4
        · exfalso; apply hq0; scalar_tac
        · exfalso; apply hq0; scalar_tac
        · exfalso; apply hh0; scalar_tac
        · scalar_tac
      simp only [ho0, ↓reduceIte]
      step as ⟨er, hnum, hden⟩
      exact ⟨rfl, rfl, hnum, hden⟩

/-- Cap soundness: `eval_flat_rate_ostc` always yields
    `0 ≤ credit_cents ≤ min(other_tax, home_tax, home_tax_limit)`. -/
theorem eval_flat_rate_ostc_caps
    (other_qualifying_income_cents : Std.I64)
    (home_flat_rate : t4a_tax_kernel.t4a_money_core.ExactRate)
    (home_tax_before_credit_cents other_state_tax_paid_cents : Std.I64)
    (round_credit_to_dollars : Bool)
    (hlim_ok : ∀ (q : Std.I64), q.val = max 0 other_qualifying_income_cents.val →
      ∃ lim : Std.I64,
        apportionment.prorate_by_ratio q home_flat_rate round_credit_to_dollars = ok lim ∧
        0 ≤ lim.val) :
    ostc.eval_flat_rate_ostc
      other_qualifying_income_cents home_flat_rate
      home_tax_before_credit_cents other_state_tax_paid_cents
      round_credit_to_dollars ⦃ out =>
        0 ≤ out.credit_cents.val ∧
        out.credit_cents.val ≤ max 0 other_state_tax_paid_cents.val ∧
        out.credit_cents.val ≤ max 0 home_tax_before_credit_cents.val ∧
        out.credit_cents.val ≤ out.home_tax_limit_cents.val ⦄ := by
  unfold ostc.eval_flat_rate_ostc
  step as ⟨home_tax, hhome_tax, hhome_nn⟩
  step as ⟨other_tax, hother_tax, hother_nn⟩
  step as ⟨qual, hqual, hqual_nn⟩
  split
  · step as ⟨er, _, _⟩
    exact ⟨by decide, by change (0 : Int) ≤ _; omega, by change (0 : Int) ≤ _; omega, by decide⟩
  · split
    · step as ⟨er, _, _⟩
      exact ⟨by decide, by change (0 : Int) ≤ _; omega, by change (0 : Int) ≤ _; omega, by decide⟩
    · split
      · step as ⟨er, _, _⟩
        exact ⟨by decide, by change (0 : Int) ≤ _; omega, by change (0 : Int) ≤ _; omega, by decide⟩
      · step as ⟨er, hnum0, hden1⟩
        have hlhs_lo : I128.min ≤ home_flat_rate.num.val * er.den.val := by
          rw [hden1]; scalar_tac
        have hlhs_hi : home_flat_rate.num.val * er.den.val ≤ I128.max := by
          rw [hden1]; scalar_tac
        have hrhs_lo : I128.min ≤ er.num.val * home_flat_rate.den.val := by
          rw [hnum0, I128.min_eq]; simp
        have hrhs_hi : er.num.val * home_flat_rate.den.val ≤ I128.max := by
          rw [hnum0, I128.max_eq]; simp
        step as ⟨cmp, hcmp⟩
        split
        · simp only [spec_ok]
          exact ⟨by decide, by change (0 : Int) ≤ _; omega, by change (0 : Int) ≤ _; omega, by decide⟩
        · obtain ⟨lim, hlim_eq, hlim_nn⟩ := hlim_ok qual hqual
          rw [hlim_eq]
          apply spec_bind (Pₘ := fun l => l = lim)
          · simp [spec_ok]
          · intro l hl; subst hl
            step as ⟨i1, _, hi1_o, hi1_l⟩
            step as ⟨i2, _, hi2_1, hi2_h⟩
            step as ⟨cred, hcred, hcred_nn⟩
            omega

/-! ## 7. Boundary & Threshold Guards (`penalties_and_intake.rs`) -/

/-- Exact total specification of `is_boundary_scalar_triggered` across all 5 variants. -/
@[step]
theorem is_boundary_scalar_triggered_spec (val : penalties_and_intake.BoundaryScalar) :
    penalties_and_intake.is_boundary_scalar_triggered val ⦃ triggered =>
      triggered = match val with
        | .Flag b => b
        | .MoneyCents c => c.val != 0
        | .Integer n => n.val != 0
        | .NonEmptyText non_empty => non_empty
        | .Ignored => false ⦄ := by
  unfold penalties_and_intake.is_boundary_scalar_triggered
  cases val with
  | Flag b => simp [spec_ok]
  | MoneyCents c =>
    unfold penalties_and_intake.is_nonzero_cents
    simp only [spec_ok]
    by_cases h : c.val = 0
    · have hc0 : c = 0#i64 := by scalar_tac
      have hb1 : (c != 0#i64) = false := by rw [hc0]; decide
      have hb2 : (c.val != 0) = false := by rw [h]; decide
      rw [hb1, hb2]
    · have hc_ne : c ≠ 0#i64 := by intro heq; apply h; rw [heq]; rfl
      have hb1 : (c != 0#i64) = true := bne_iff_ne.mpr hc_ne
      have hb2 : (c.val != 0) = true := bne_iff_ne.mpr h
      rw [hb1, hb2]
  | Integer n =>
    unfold penalties_and_intake.is_nonzero_int
    simp only [spec_ok]
    by_cases h : n.val = 0
    · have hn0 : n = 0#i64 := by scalar_tac
      have hb1 : (n != 0#i64) = false := by rw [hn0]; decide
      have hb2 : (n.val != 0) = false := by rw [h]; decide
      rw [hb1, hb2]
    · have hn_ne : n ≠ 0#i64 := by intro heq; apply h; rw [heq]; rfl
      have hb1 : (n != 0#i64) = true := bne_iff_ne.mpr hn_ne
      have hb2 : (n.val != 0) = true := bne_iff_ne.mpr h
      rw [hb1, hb2]
  | NonEmptyText non_empty => simp [spec_ok]
  | Ignored => simp [spec_ok]

/-- `clamp_cents_to_cap` is total and clamps into `[0, max 0 cap_cents]`. -/
@[step]
theorem clamp_cents_to_cap_spec (amount_cents cap_cents : Std.I64) :
    penalties_and_intake.clamp_cents_to_cap amount_cents cap_cents ⦃ y =>
      y.val = min (max 0 amount_cents.val) (max 0 cap_cents.val) ∧
      0 ≤ y.val ∧ y.val ≤ max 0 cap_cents.val ⦄ := by
  unfold penalties_and_intake.clamp_cents_to_cap
  step as ⟨a, ha, ha_nn⟩
  step as ⟨c, hc, hc_nn⟩
  step as ⟨res, hres, _, hres_c⟩
  exact ⟨by rw [hres, ha, hc], by omega, by omega⟩

/-- Single-employer taxpayers never receive an excess Social Security tax credit. -/
theorem compute_excess_ss_tax_cents_single_employer
    (ss_tax_withheld_cents max_ss_tax_cents : Std.I64) :
    penalties_and_intake.compute_excess_ss_tax_cents
      ss_tax_withheld_cents max_ss_tax_cents false = ok 0#i64 := by
  unfold penalties_and_intake.compute_excess_ss_tax_cents
  simp

/-- Shared zero-floor subtraction, including the CA Schedule P (540) worksheet. -/
theorem compute_excess_above_cap_cents_spec (amount cap : Std.I64)
    (hsub_lo : I64.min ≤ amount.val - cap.val)
    (hsub_hi : amount.val - cap.val ≤ I64.max) :
    penalties_and_intake.compute_excess_above_cap_cents amount cap ⦃ y =>
      y.val = max 0 (amount.val - cap.val) ∧ 0 ≤ y.val ⦄ := by
  unfold penalties_and_intake.compute_excess_above_cap_cents
  step as ⟨diff, hdiff⟩
  step as ⟨res, hres, hres_nn⟩
  exact ⟨by rw [hres, hdiff], hres_nn⟩

/-- Multi-employer excess Social Security tax credit equals `max(0, withheld - max_ss_tax)`. -/
theorem compute_excess_ss_tax_cents_multi_employer
    (ss_tax_withheld_cents max_ss_tax_cents : Std.I64)
    (hsub_lo : I64.min ≤ ss_tax_withheld_cents.val - max_ss_tax_cents.val)
    (hsub_hi : ss_tax_withheld_cents.val - max_ss_tax_cents.val ≤ I64.max) :
    penalties_and_intake.compute_excess_ss_tax_cents
      ss_tax_withheld_cents max_ss_tax_cents true ⦃ y =>
        y.val = max 0 (ss_tax_withheld_cents.val - max_ss_tax_cents.val) ∧ 0 ≤ y.val ⦄ := by
  simpa [penalties_and_intake.compute_excess_ss_tax_cents] using
    compute_excess_above_cap_cents_spec ss_tax_withheld_cents max_ss_tax_cents hsub_lo hsub_hi

/-! ## 8. Alternative Minimum Tax (CA Schedule P and federal Form 6251) -/

/-- For nonnegative tax inputs, Schedule P line 26's arithmetic clears exactly when
    tentative minimum tax is at or below regular tax. The graph handles filing diagnostics. -/
theorem schedule_p_excess_zero_iff (tentative regular : Std.I64)
    (ht : 0 ≤ tentative.val) (hr : 0 ≤ regular.val) :
    penalties_and_intake.compute_excess_above_cap_cents tentative regular ⦃ y =>
      y.val = 0 ↔ tentative.val ≤ regular.val ⦄ := by
  have ht_bound : tentative.val ≤ I64.max := by scalar_tac
  have hr_bound : regular.val ≤ I64.max := by scalar_tac
  have hmin := I64.min_eq
  have hmax := I64.max_eq
  apply spec_mono (compute_excess_above_cap_cents_spec tentative regular (by omega) (by omega))
  intro y hy
  omega

/-- The Schedule P line 21 add-back and line 22 phaseout multiply nonnegative cents
    by 25%, with half-cent ties rounding up (`ftb.ischp.2025`, lines 21 and 22). -/
theorem schedule_p_quarter_rate (amount : Std.I64) (hn : 0 ≤ amount.val) :
    _root_.t4a_money_core.mul_rate_cents amount ⟨1#i128, 4#i128⟩ ⦃ y =>
      y.val = (amount.val + 2) / 4 ⦄ := by
  have hb := T4AAeneas.divRoundHalfAwaySpec_exact_nonneg hn (by decide : 0 < (4 : Int))
  have hround : T4AAeneas.divRoundHalfAwaySpec amount.val 4 = (amount.val + 2) / 4 := by
    omega
  have ha : amount.val ≤ I64.max := by scalar_tac
  have hlo := I64.min_eq
  have hhi := I64.max_eq
  have hprodlo := I128.min_eq
  have hprodhi := I128.max_eq
  have hspec : _root_.t4a_money_core.mul_rate_cents amount ⟨1#i128, 4#i128⟩ ⦃ y =>
      y.val = T4AAeneas.divRoundHalfAwaySpec (amount.val * 1) 4 ⦄ := by
    refine T4AAeneas.mul_rate_cents_spec amount ⟨1#i128, 4#i128⟩ ?_ ?_ (by decide) ?_
      (by change I128.min < (4 : Int); omega)
      (by change (8 : Int) ≤ I128.max; omega) ?_ ?_
    · change I128.min ≤ amount.val * 1
      omega
    · change amount.val * 1 ≤ I128.max
      omega
    · exact fun h => (by decide : (4 : Int) ≠ -1) h.2
    · change I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (amount.val * 1) 4
      rw [Int.mul_one, hround]
      omega
    · change T4AAeneas.divRoundHalfAwaySpec (amount.val * 1) 4 ≤ I64.max
      rw [Int.mul_one, hround]
      omega
  simpa only [Int.mul_one, hround] using hspec

/-- Schedule P line 24 multiplies nonnegative line 23 by 7%, rounded to cents
    (`ftb.schp.2025`, line 24). -/
theorem schedule_p_tentative_tax_rate (amount : Std.I64) (hn : 0 ≤ amount.val) :
    _root_.t4a_money_core.mul_rate_cents amount ⟨7#i128, 100#i128⟩ ⦃ y =>
      y.val = (amount.val * 7 + 50) / 100 ⦄ := by
  have hb := T4AAeneas.divRoundHalfAwaySpec_exact_nonneg
    (by omega : 0 ≤ amount.val * 7) (by decide : 0 < (100 : Int))
  have hround : T4AAeneas.divRoundHalfAwaySpec (amount.val * 7) 100 =
      (amount.val * 7 + 50) / 100 := by omega
  have ha : amount.val ≤ I64.max := by scalar_tac
  have hlo := I64.min_eq
  have hhi := I64.max_eq
  have hprodlo := I128.min_eq
  have hprodhi := I128.max_eq
  rw [← hround]
  refine T4AAeneas.mul_rate_cents_spec amount ⟨7#i128, 100#i128⟩ ?_ ?_ (by decide) ?_
    (by change I128.min < (100 : Int); omega)
    (by change (200 : Int) ≤ I128.max; omega) ?_ ?_
  · change I128.min ≤ amount.val * 7
    omega
  · change amount.val * 7 ≤ I128.max
    omega
  · exact fun h => (by decide : (100 : Int) ≠ -1) h.2
  · change I64.min ≤ T4AAeneas.divRoundHalfAwaySpec (amount.val * 7) 100
    rw [hround]
    omega
  · change T4AAeneas.divRoundHalfAwaySpec (amount.val * 7) 100 ≤ I64.max
    rw [hround]
    omega

/-- Form 6251 lines 9 and 11 floor each subtraction independently. On nonnegative
    tax and credit inputs both differences fit in signed cents. -/
theorem compute_amt_final_spec (tentative credit regular : Std.I64)
    (ht : 0 ≤ tentative.val) (hc : 0 ≤ credit.val) (hr : 0 ≤ regular.val) :
    credits_retirement.compute_amt_final tentative credit regular ⦃ out =>
      out.1.val = max 0 (tentative.val - credit.val) ∧
      out.2.val = max 0 (max 0 (tentative.val - credit.val) - regular.val) ⦄ := by
  unfold credits_retirement.compute_amt_final
  have ht_bound : tentative.val ≤ I64.max := by scalar_tac
  have hc_bound : credit.val ≤ I64.max := by scalar_tac
  have hr_bound : regular.val ≤ I64.max := by scalar_tac
  have hmin := I64.min_eq
  have hmax := I64.max_eq
  step as ⟨net, hnet⟩
  step as ⟨line9, hline9, hline9_nonneg⟩
  have hline9_bound : line9.val ≤ I64.max := by scalar_tac
  step as ⟨excess, hexcess⟩
  step as ⟨line11, hline11, _⟩
  exact ⟨by rw [hline9, hnet], by rw [hline11, hexcess, hline9, hnet]⟩

end T4AAeneas.TaxKernel
