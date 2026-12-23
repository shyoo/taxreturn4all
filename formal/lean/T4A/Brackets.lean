import T4A.Money

namespace T4A

/-- A progressive tax bracket row matching `crates/t4a-fed-2025/src/lib.rs`:
    income over `over` (in cents) is taxed at rational rate `rateNum / rateDen`
    until the next row's `over`. -/
structure Bracket where
  over : Int
  rateNum : Int
  rateDen : Int
  deriving Repr, BEq

def Bracket.valid (b : Bracket) : Prop :=
  0 ≤ b.over ∧ 0 ≤ b.rateNum ∧ 0 < b.rateDen

/-- A bracket table is well-formed when every row has non-negative threshold,
    non-negative numerator, positive denominator, and non-decreasing thresholds. -/
def WellFormed : List Bracket → Prop
  | [] => True
  | [b] => b.valid
  | b₁ :: b₂ :: rest => b₁.valid ∧ b₁.over ≤ b₂.over ∧ WellFormed (b₂ :: rest)

def sliceWidth (taxable : Int) (b : Bracket) (nextOver? : Option Int) : Int :=
  if taxable ≤ b.over then
    0
  else
    let top := match nextOver? with
      | none => taxable
      | some nextOver => min nextOver taxable
    top - b.over

def sliceTax (taxable : Int) (b : Bracket) (nextOver? : Option Int) : Int :=
  divRoundHalfAway (sliceWidth taxable b nextOver? * b.rateNum) b.rateDen

/-- Piecewise progressive bracket tax matching `bracket_tax` in `crates/t4a-fed-2025/src/lib.rs`. -/
def evalBrackets (taxable : Int) : List Bracket → Int
  | [] => 0
  | [b] => sliceTax taxable b none
  | b₁ :: b₂ :: rest => sliceTax taxable b₁ (some b₂.over) + evalBrackets taxable (b₂ :: rest)

def totalWidth (taxable : Int) : List Bracket → Int
  | [] => 0
  | [b] => sliceWidth taxable b none
  | b₁ :: b₂ :: rest => sliceWidth taxable b₁ (some b₂.over) + totalWidth taxable (b₂ :: rest)

private theorem sliceWidth_nonneg (taxable : Int) (b : Bracket) (nextOver? : Option Int)
    (hnext : ∀ no, nextOver? = some no → b.over ≤ no) :
    0 ≤ sliceWidth taxable b nextOver? := by
  unfold sliceWidth
  cases nextOver? with
  | none => dsimp only; split <;> omega
  | some no =>
    have hle := hnext no rfl
    dsimp only
    split <;> omega

private theorem sliceWidth_mono {x y : Int} (hxy : x ≤ y) (b : Bracket) (nextOver? : Option Int)
    (hnext : ∀ no, nextOver? = some no → b.over ≤ no) :
    sliceWidth x b nextOver? ≤ sliceWidth y b nextOver? := by
  unfold sliceWidth
  cases nextOver? with
  | none => dsimp only; split <;> split <;> omega
  | some no =>
    have hle := hnext no rfl
    dsimp only
    split <;> split <;> omega

private theorem sliceTax_nonneg (taxable : Int) (b : Bracket) (hb : b.valid)
    (nextOver? : Option Int) (hnext : ∀ no, nextOver? = some no → b.over ≤ no) :
    0 ≤ sliceTax taxable b nextOver? := by
  unfold sliceTax
  have hw := sliceWidth_nonneg taxable b nextOver? hnext
  exact divRoundHalfAway_nonneg (Int.mul_nonneg hw hb.2.1) hb.2.2

private theorem sliceTax_mono {x y : Int} (hxy : x ≤ y) (b : Bracket) (hb : b.valid)
    (nextOver? : Option Int) (hnext : ∀ no, nextOver? = some no → b.over ≤ no) :
    sliceTax x b nextOver? ≤ sliceTax y b nextOver? := by
  unfold sliceTax
  have hwm := sliceWidth_mono hxy b nextOver? hnext
  have hmul : sliceWidth x b nextOver? * b.rateNum ≤ sliceWidth y b nextOver? * b.rateNum :=
    Int.mul_le_mul_of_nonneg_right hwm hb.2.1
  exact divRoundHalfAway_mono hmul hb.2.2

/-- Non-negativity: for any well-formed bracket table and any taxable income, tax is ≥ 0. -/
theorem evalBrackets_nonneg (bs : List Bracket) (hwf : WellFormed bs) (taxable : Int) :
    0 ≤ evalBrackets taxable bs := by
  match bs with
  | [] => simp [evalBrackets]
  | [b] =>
    simp only [evalBrackets]
    exact sliceTax_nonneg taxable b hwf none (fun _ h => by cases h)
  | b₁ :: b₂ :: rest =>
    rcases hwf with ⟨hb₁, hle, hwf'⟩
    simp only [evalBrackets]
    have h1 := sliceTax_nonneg taxable b₁ hb₁ (some b₂.over) (fun no h => by cases h; exact hle)
    have h2 := evalBrackets_nonneg (b₂ :: rest) hwf' taxable
    omega

/-- Monotonicity: for any well-formed bracket table, `0 ≤ x ≤ y → evalBrackets x bs ≤ evalBrackets y bs`. -/
theorem evalBrackets_monotone (bs : List Bracket) (hwf : WellFormed bs)
    {x y : Int} (_hx : 0 ≤ x) (hxy : x ≤ y) :
    evalBrackets x bs ≤ evalBrackets y bs := by
  match bs with
  | [] => simp [evalBrackets]
  | [b] =>
    simp only [evalBrackets]
    exact sliceTax_mono hxy b hwf none (fun _ h => by cases h)
  | b₁ :: b₂ :: rest =>
    rcases hwf with ⟨hb₁, hle, hwf'⟩
    simp only [evalBrackets]
    have h1 := sliceTax_mono hxy b₁ hb₁ (some b₂.over) (fun no h => by cases h; exact hle)
    have h2 := evalBrackets_monotone (b₂ :: rest) hwf' _hx hxy
    omega

private theorem totalWidth_le_sub (b : Bracket) (rest : List Bracket)
    (hwf : WellFormed (b :: rest)) (taxable : Int) :
    totalWidth taxable (b :: rest) ≤ max 0 (taxable - b.over) := by
  match rest with
  | [] =>
    simp only [totalWidth, sliceWidth]
    split <;> omega
  | b₂ :: rest' =>
    rcases hwf with ⟨_, hle, hwf'⟩
    have ih := totalWidth_le_sub b₂ rest' hwf' taxable
    simp only [totalWidth, sliceWidth]
    split <;> omega

private theorem totalWidth_le_taxable (bs : List Bracket) (hwf : WellFormed bs)
    (taxable : Int) (ht : 0 ≤ taxable) :
    totalWidth taxable bs ≤ taxable := by
  match bs with
  | [] => simp [totalWidth]; exact ht
  | b :: rest =>
    have hb_over : 0 ≤ b.over := by
      cases rest with
      | nil => exact hwf.1
      | cons b₂ _ => exact hwf.1.1
    have hsub := totalWidth_le_sub b rest hwf taxable
    omega

private theorem mul_le_cancel_left {c x y : Int} (hc : 0 < c) (h : c * x ≤ c * y) : x ≤ y := by
  by_cases hle : x ≤ y
  · exact hle
  · have hge : y + 1 ≤ x := by omega
    have hmul : c * (y + 1) ≤ c * x := Int.mul_le_mul_of_nonneg_left hge (by omega)
    rw [Int.mul_add, Int.mul_one] at hmul
    omega

private theorem sliceTax_bound (taxable : Int) (b : Bracket) (hb : b.valid)
    (nextOver? : Option Int) (hnext : ∀ no, nextOver? = some no → b.over ≤ no)
    (maxNum maxDen : Int) (hmax_pos : 0 < maxDen)
    (hbound : b.rateNum * maxDen ≤ maxNum * b.rateDen) :
    2 * maxDen * sliceTax taxable b nextOver? ≤
      2 * sliceWidth taxable b nextOver? * maxNum + maxDen := by
  have hw : 0 ≤ sliceWidth taxable b nextOver? := sliceWidth_nonneg taxable b nextOver? hnext
  have hexact := divRoundHalfAway_exact_nonneg (Int.mul_nonneg hw hb.2.1) hb.2.2
  change 2 * (b.rateDen * sliceTax taxable b nextOver?) - b.rateDen ≤
      2 * (sliceWidth taxable b nextOver? * b.rateNum) ∧ _ at hexact
  have hmul1 : maxDen * (2 * (b.rateDen * sliceTax taxable b nextOver?) - b.rateDen) ≤
      maxDen * (2 * (sliceWidth taxable b nextOver? * b.rateNum)) :=
    Int.mul_le_mul_of_nonneg_left hexact.1 (by omega)
  have hrate : 2 * sliceWidth taxable b nextOver? * (b.rateNum * maxDen) ≤
      2 * sliceWidth taxable b nextOver? * (maxNum * b.rateDen) :=
    Int.mul_le_mul_of_nonneg_left hbound (by omega)
  have hlhs : maxDen * (2 * (b.rateDen * sliceTax taxable b nextOver?) - b.rateDen) =
      b.rateDen * (2 * maxDen * sliceTax taxable b nextOver?) - b.rateDen * maxDen := by
    rw [Int.mul_sub]
    have h1 : maxDen * (2 * (b.rateDen * sliceTax taxable b nextOver?)) =
        b.rateDen * (2 * maxDen * sliceTax taxable b nextOver?) := by ac_rfl
    have h2 : maxDen * b.rateDen = b.rateDen * maxDen := by ac_rfl
    rw [h1, h2]
  have hrhs1 : maxDen * (2 * (sliceWidth taxable b nextOver? * b.rateNum)) =
      2 * sliceWidth taxable b nextOver? * (b.rateNum * maxDen) := by ac_rfl
  have hrhs2 : 2 * sliceWidth taxable b nextOver? * (maxNum * b.rateDen) =
      b.rateDen * (2 * sliceWidth taxable b nextOver? * maxNum) := by ac_rfl
  rw [hlhs, hrhs1] at hmul1
  rw [hrhs2] at hrate
  have hcomb : b.rateDen * (2 * maxDen * sliceTax taxable b nextOver?) ≤
      b.rateDen * (2 * sliceWidth taxable b nextOver? * maxNum + maxDen) := by
    rw [Int.mul_add]
    omega
  exact mul_le_cancel_left hb.2.2 hcomb

private theorem evalBrackets_width_bound (bs : List Bracket) (hwf : WellFormed bs)
    (taxable : Int) (maxNum maxDen : Int) (hmax_pos : 0 < maxDen)
    (hbound : ∀ b ∈ bs, b.rateNum * maxDen ≤ maxNum * b.rateDen) :
    2 * maxDen * evalBrackets taxable bs ≤
      2 * totalWidth taxable bs * maxNum + maxDen * bs.length := by
  match bs with
  | [] => simp [evalBrackets, totalWidth]
  | [b] =>
    simp only [evalBrackets, totalWidth, List.length_singleton, Int.ofNat_one, Int.mul_one]
    exact sliceTax_bound taxable b hwf none (fun _ h => by cases h)
      maxNum maxDen hmax_pos (hbound b (List.Mem.head []))
  | b₁ :: b₂ :: rest =>
    rcases hwf with ⟨hb₁, hle, hwf'⟩
    have ih := evalBrackets_width_bound (b₂ :: rest) hwf' taxable maxNum maxDen hmax_pos
      (fun b hb => hbound b (List.Mem.tail b₁ hb))
    have hslice := sliceTax_bound taxable b₁ hb₁ (some b₂.over) (fun no h => by cases h; exact hle)
      maxNum maxDen hmax_pos (hbound b₁ (List.Mem.head (b₂ :: rest)))
    simp only [evalBrackets, totalWidth, List.length_cons, Int.natCast_add, Int.ofNat_one] at ih ⊢
    rw [Int.mul_add (2 * maxDen), Int.mul_add 2, Int.add_mul _ _ maxNum, Int.mul_add maxDen]
    omega

/-- Upper bound by maximum bracket rate (with per-slice half-cent rounding slack):
    `2 * maxDen * evalBrackets taxable bs ≤ 2 * taxable * maxNum + maxDen * bs.length`. -/
theorem evalBrackets_le_maxRate (bs : List Bracket) (hwf : WellFormed bs)
    (taxable : Int) (ht : 0 ≤ taxable) (maxNum maxDen : Int)
    (hmax_nn : 0 ≤ maxNum) (hmax_pos : 0 < maxDen)
    (hbound : ∀ b ∈ bs, b.rateNum * maxDen ≤ maxNum * b.rateDen) :
    2 * maxDen * evalBrackets taxable bs ≤ 2 * taxable * maxNum + maxDen * bs.length := by
  have h1 := evalBrackets_width_bound bs hwf taxable maxNum maxDen hmax_pos hbound
  have hw := totalWidth_le_taxable bs hwf taxable ht
  have hmul : 2 * totalWidth taxable bs * maxNum ≤ 2 * taxable * maxNum := by
    have h2 : 2 * totalWidth taxable bs ≤ 2 * taxable := by omega
    exact Int.mul_le_mul_of_nonneg_right h2 hmax_nn
  omega

/-- Corollary comparing directly against `divRoundHalfAway (taxable * maxNum) maxDen`. -/
theorem evalBrackets_le_maxRate_rounded (bs : List Bracket) (hwf : WellFormed bs)
    (taxable : Int) (ht : 0 ≤ taxable) (maxNum maxDen : Int)
    (hmax_nn : 0 ≤ maxNum) (hmax_pos : 0 < maxDen)
    (hbound : ∀ b ∈ bs, b.rateNum * maxDen ≤ maxNum * b.rateDen) :
    evalBrackets taxable bs ≤ divRoundHalfAway (taxable * maxNum) maxDen + bs.length := by
  by_cases hle : evalBrackets taxable bs ≤ divRoundHalfAway (taxable * maxNum) maxDen + bs.length
  · exact hle
  · have hge : divRoundHalfAway (taxable * maxNum) maxDen + bs.length + 1 ≤ evalBrackets taxable bs := by
      omega
    have hmul := Int.mul_le_mul_of_nonneg_left hge (by omega : 0 ≤ 2 * maxDen)
    rw [Int.mul_add, Int.mul_add, Int.mul_one,
        Int.mul_assoc 2 maxDen (divRoundHalfAway (taxable * maxNum) maxDen),
        Int.mul_assoc 2 maxDen (bs.length : Int)] at hmul
    have h1 := evalBrackets_le_maxRate bs hwf taxable ht maxNum maxDen hmax_nn hmax_pos hbound
    rw [Int.mul_assoc 2 taxable maxNum] at h1
    have h2 := divRoundHalfAway_exact_nonneg (Int.mul_nonneg ht hmax_nn) hmax_pos
    have hlen : (0 : Int) ≤ maxDen * (bs.length : Int) :=
      Int.mul_nonneg (by omega) (Int.natCast_nonneg _)
    omega

end T4A
