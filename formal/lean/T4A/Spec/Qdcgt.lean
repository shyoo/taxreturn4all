import T4A.Money
import T4A.Brackets

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

/-- Complete 25-line output of the Qualified Dividends and Capital Gain Tax Worksheet
    (`irs.p505.2026`, Worksheet 2-7, pp. 38–39; `irs.rp-25-32.2025 § 4.03`, p. 13;
    `congress.usc26.2026 § 1(h)`). -/
structure QdcgtResult where
  l1  : Int
  l2  : Int
  l3  : Int
  l4  : Int
  l5  : Int
  l6  : Int
  l7  : Int
  l8  : Int
  l9  : Int
  l10 : Int
  l11 : Int
  l12 : Int
  l13 : Int
  l14 : Int
  l15 : Int
  l16 : Int
  l17 : Int
  l18 : Int
  l19 : Int
  l20 : Int
  l21 : Int
  l22 : Int
  l23 : Int
  l24 : Int
  l25 : Int
  deriving Repr, BEq

/-- Evaluates the 25-line Qualified Dividends and Capital Gain Tax Worksheet directly from
    `irs.p505.2026`, Worksheet 2-7, pp. 38–39 (`congress.usc26.2026 § 1(h)`). -/
def qdcgtWorksheet (regularTaxFn : Int → Int)
    (zeroCeil fifteenCeil taxable qualDiv netCapGain : Int) : QdcgtResult :=
  let l1 := max 0 taxable
  let l2 := max 0 qualDiv
  let l3 := max 0 netCapGain
  let l4 := l2 + l3
  let l5 := max 0 (l1 - l4)
  let l6 := zeroCeil
  let l7 := min l1 l6
  let l8 := min l5 l7
  let l9 := max 0 (l7 - l8)
  let l10 := min l1 l4
  let l11 := l9
  let l12 := max 0 (l10 - l11)
  let l13 := fifteenCeil
  let l14 := min l1 l13
  let l15 := l5 + l9
  let l16 := max 0 (l14 - l15)
  let l17 := min l12 l16
  let l18 := roundDollars (divRoundHalfAway (l17 * 15) 100)
  let l19 := l9 + l17
  let l20 := max 0 (l10 - l19)
  let l21 := roundDollars (divRoundHalfAway (l20 * 20) 100)
  let l22 := regularTaxFn l5
  let l23 := l18 + l21 + l22
  let l24 := regularTaxFn l1
  let l25 := min l23 l24
  { l1, l2, l3, l4, l5, l6, l7, l8, l9, l10, l11, l12, l13,
    l14, l15, l16, l17, l18, l19, l20, l21, l22, l23, l24, l25 }

/-- Line 25 never exceeds regular ordinary income tax on Line 1. -/
theorem qdcgt_le_regularTax (regularTaxFn : Int → Int)
    (zeroCeil fifteenCeil taxable qualDiv netCapGain : Int) :
    let r := qdcgtWorksheet regularTaxFn zeroCeil fifteenCeil taxable qualDiv netCapGain
    r.l25 ≤ regularTaxFn r.l1 := by
  simp only [qdcgtWorksheet]
  omega

/-- When qualified dividends and net capital gain are both non-positive, the worksheet
    collapses to ordinary tax on Line 1 (`l25 = regularTaxFn l1`). -/
theorem qdcgt_zero_pref_eq_regular (regularTaxFn : Int → Int)
    (zeroCeil fifteenCeil taxable qualDiv netCapGain : Int)
    (hqd : qualDiv ≤ 0) (hcg : netCapGain ≤ 0) :
    let r := qdcgtWorksheet regularTaxFn zeroCeil fifteenCeil taxable qualDiv netCapGain
    r.l25 = regularTaxFn r.l1 := by
  have hl2 : max 0 qualDiv = 0 := by omega
  have hl3 : max 0 netCapGain = 0 := by omega
  have hr0 : roundDollars 0 = 0 := by
    unfold roundDollars
    rw [divRoundHalfAway_zero 100 (by omega)]
    omega
  have hl5_eq : max 0 (max 0 taxable) = max 0 taxable := by omega
  have hl10_eq : min (max 0 taxable) 0 = 0 := by omega
  have hz9 : max 0 (min (max 0 taxable) zeroCeil -
      min (max 0 taxable) (min (max 0 taxable) zeroCeil)) = 0 := by omega
  have hz0 : max (0 : Int) 0 = 0 := by omega
  have hz17 : ∀ x : Int, min 0 (max 0 x) = 0 := fun x => by omega
  unfold qdcgtWorksheet
  simp only [hl2, hl3, Int.add_zero, Int.sub_zero, hl5_eq, hl10_eq, hz9, hz0, hz17,
    Int.zero_mul, divRoundHalfAway_zero 100 (by omega), hr0]
  omega

/-- Exact bucket conservation across the 0% (`l9`), 15% (`l17`), and 20% (`l20`) preferential
    slices: `l9 + l17 + l20 = l10`. -/
theorem qdcgt_bucket_conservation (regularTaxFn : Int → Int)
    (zeroCeil fifteenCeil taxable qualDiv netCapGain : Int) :
    let r := qdcgtWorksheet regularTaxFn zeroCeil fifteenCeil taxable qualDiv netCapGain
    r.l9 + r.l17 + r.l20 = r.l10 := by
  simp only [qdcgtWorksheet]
  omega

/-- Line 25 is non-negative whenever the supplied ordinary tax function is non-negative. -/
theorem qdcgt_nonneg (regularTaxFn : Int → Int)
    (hreg : ∀ x, 0 ≤ regularTaxFn x)
    (zeroCeil fifteenCeil taxable qualDiv netCapGain : Int) :
    0 ≤ (qdcgtWorksheet regularTaxFn zeroCeil fifteenCeil taxable qualDiv netCapGain).l25 := by
  have hmin_nn : ∀ a b c d : Int, 0 ≤ a → 0 ≤ b → 0 ≤ c → 0 ≤ d → 0 ≤ min (a + b + c) d :=
    fun _ _ _ _ _ _ _ _ => by omega
  have hr15 : ∀ x : Int, 0 ≤ x → 0 ≤ roundDollars (divRoundHalfAway (x * 15) 100) :=
    fun _ hx => roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega : 0 < (100 : Int)))
  have hr20 : ∀ x : Int, 0 ≤ x → 0 ≤ roundDollars (divRoundHalfAway (x * 20) 100) :=
    fun _ hx => roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega : 0 < (100 : Int)))
  dsimp only [qdcgtWorksheet]
  exact hmin_nn _ _ _ _ (hr15 _ (by omega)) (hr20 _ (by omega)) (hreg _) (hreg _)

end T4A.Spec
