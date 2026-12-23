namespace T4A

/-- FIFO carryover absorption across ordered buckets (oldest to newest), matching the
    charitable carryover FIFO schedule in `crates/t4a-fed-2025/src/rules/scha.rs`.
    Returns `(used, remaining)`. -/
def applyFifo : List Int → Int → List Int × List Int
  | [], _ => ([], [])
  | b :: bs, cap =>
    let used := min b (max cap 0)
    let rem := b - used
    let (usedRest, remRest) := applyFifo bs (cap - used)
    (used :: usedRest, rem :: remRest)

private theorem applyFifo_invariants (buckets : List Int) (cap : Int)
    (hb : ∀ b ∈ buckets, 0 ≤ b) (hcap : 0 ≤ cap) :
    let (used, remaining) := applyFifo buckets cap
    (∀ u ∈ used, 0 ≤ u) ∧
    (∀ r ∈ remaining, 0 ≤ r) ∧
    used.sum ≤ cap ∧
    used.sum + remaining.sum = buckets.sum := by
  induction buckets generalizing cap with
  | nil =>
    simp [applyFifo]
    exact hcap
  | cons b bs ih =>
    have hb0 : 0 ≤ b := hb b (List.Mem.head bs)
    have hbs : ∀ x ∈ bs, 0 ≤ x := fun x hx => hb x (List.Mem.tail b hx)
    simp only [applyFifo]
    have hu_nn : 0 ≤ min b (max cap 0) := by omega
    have hr_nn : 0 ≤ b - min b (max cap 0) := by omega
    have hcap' : 0 ≤ cap - min b (max cap 0) := by omega
    have ih_res := ih (cap - min b (max cap 0)) hbs hcap'
    rcases ih_res with ⟨hu_rest, hr_rest, hsum_cap, hcons⟩
    refine ⟨?_, ?_, ?_, ?_⟩
    · intro x hx
      rcases List.mem_cons.mp hx with rfl | hx'
      · exact hu_nn
      · exact hu_rest x hx'
    · intro x hx
      rcases List.mem_cons.mp hx with rfl | hx'
      · exact hr_nn
      · exact hr_rest x hx'
    · simp only [List.sum_cons]
      omega
    · simp only [List.sum_cons]
      omega

/-- All absorbed (`used`) amounts are non-negative when buckets and cap are non-negative. -/
theorem applyFifo_used_nonneg {buckets : List Int} {cap : Int}
    (hb : ∀ b ∈ buckets, 0 ≤ b) (hcap : 0 ≤ cap) :
    ∀ u ∈ (applyFifo buckets cap).1, 0 ≤ u :=
  (applyFifo_invariants buckets cap hb hcap).1

/-- All remaining unabsorbed (`remaining`) amounts are non-negative when buckets and cap are non-negative. -/
theorem applyFifo_remaining_nonneg {buckets : List Int} {cap : Int}
    (hb : ∀ b ∈ buckets, 0 ≤ b) (hcap : 0 ≤ cap) :
    ∀ r ∈ (applyFifo buckets cap).2, 0 ≤ r :=
  (applyFifo_invariants buckets cap hb hcap).2.1

/-- Total absorbed amount never exceeds available capacity `cap`. -/
theorem applyFifo_sum_used_le_cap {buckets : List Int} {cap : Int}
    (hb : ∀ b ∈ buckets, 0 ≤ b) (hcap : 0 ≤ cap) :
    (applyFifo buckets cap).1.sum ≤ cap :=
  (applyFifo_invariants buckets cap hb hcap).2.2.1

/-- Exact conservation: total used + total remaining equals total opening buckets. -/
theorem applyFifo_conservation {buckets : List Int} {cap : Int}
    (hb : ∀ b ∈ buckets, 0 ≤ b) (hcap : 0 ≤ cap) :
    (applyFifo buckets cap).1.sum + (applyFifo buckets cap).2.sum = buckets.sum :=
  (applyFifo_invariants buckets cap hb hcap).2.2.2

end T4A
