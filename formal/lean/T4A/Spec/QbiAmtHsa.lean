import T4A.Money

namespace T4A.Spec

open T4A

private theorem roundDollars_nonneg {n : Int} (hn : 0 ≤ n) : 0 ≤ roundDollars n := by
  unfold roundDollars
  have h := divRoundHalfAway_nonneg hn (by omega : 0 < (100 : Int))
  omega

private theorem divRoundHalfAway_add_mul_right {n k d : Int} (hn : 0 ≤ n) (hk : 0 ≤ k)
    (hd : 0 < d) :
    divRoundHalfAway (n + k * d) d = divRoundHalfAway n d + k := by
  have hsum_nn : 0 ≤ n + k * d := by
    have hkd : 0 ≤ k * d := Int.mul_nonneg hk (by omega)
    omega
  have hb1 := divRoundHalfAway_exact_nonneg hn hd
  have hb2 := divRoundHalfAway_exact_nonneg hsum_nn hd
  have hdist : d * (divRoundHalfAway n d + k) = d * divRoundHalfAway n d + k * d := by
    rw [Int.mul_add, Int.mul_comm d k]
  have hcmp : ∀ a b : Int,
      2 * (d * a) - d < 2 * (d * b) + d ∧ 2 * (d * b) - d < 2 * (d * a) + d → a = b := by
    intro a b ⟨h1, h2⟩
    by_cases heq : a = b
    · exact heq
    · by_cases hlt : a < b
      · have hge : a + 1 ≤ b := by omega
        have hmul : d * (a + 1) ≤ d * b := Int.mul_le_mul_of_nonneg_left hge (by omega)
        rw [Int.mul_add, Int.mul_one] at hmul
        omega
      · have hge : b + 1 ≤ a := by omega
        have hmul : d * (b + 1) ≤ d * a := Int.mul_le_mul_of_nonneg_left hge (by omega)
        rw [Int.mul_add, Int.mul_one] at hmul
        omega
  apply hcmp
  constructor <;> omega

/-! ### Form 8995 Qualified Business Income Deduction (20% cap & non-negativity)

Primary sources: `congress.usc26.2026 § 199A(a), (i)`; `congress.pl119-21.2025 § 70105` pp. 91–92;
`irs.rp-25-32.2025 § 4.26` pp. 21–22; `irs.dft.f8995.2026`; `irs.i8995.2025`. -/

/-- Form 8995 Line 5: `20%` of positive total QBI, rounded to whole dollars. -/
def f8995QbiComponent (totalQbi : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 totalQbi * 20) 100)

/-- Form 8995 Line 9: `20%` of positive net qualified REIT dividends and PTP income. -/
def f8995ReitComponent (reitPtp : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 reitPtp * 20) 100)

/-- Form 8995 Line 14: `20%` taxable-income limitation (`max 0 (l11 - l12)`). -/
def f8995TiLimit (taxableBeforeQbi netCapGain : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 (taxableBeforeQbi - netCapGain) * 20) 100)

/-- Form 8995 standard QBI deduction before the § 199A(i) active minimum (`min (l5 + l9) l14`). -/
def f8995StandardDeduction (totalQbi reitPtp taxableBeforeQbi netCapGain : Int) : Int :=
  min (f8995QbiComponent totalQbi + f8995ReitComponent reitPtp)
      (f8995TiLimit taxableBeforeQbi netCapGain)

/-- Form 8995 Line 15 including the TY2026 § 199A(i) `$400` minimum deduction when
    active § 469(h) QBI is at least `$1,000` (`100000` cents). -/
def f8995Deduction (totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi : Int) : Int :=
  let l10 := f8995QbiComponent totalQbi + f8995ReitComponent reitPtp
  let activeMinApplies := 100000 ≤ activeQbi
  if l10 = 0 ∧ ¬ activeMinApplies then 0
  else
    let standard := min l10 (f8995TiLimit taxableBeforeQbi netCapGain)
    if activeMinApplies then max standard 40000 else standard

/-- Standard Form 8995 deduction is bounded in `[0, min (l5 + l9) l14]`. -/
theorem f8995Standard_bounds (totalQbi reitPtp taxableBeforeQbi netCapGain : Int) :
    let d := f8995StandardDeduction totalQbi reitPtp taxableBeforeQbi netCapGain
    let l5 := f8995QbiComponent totalQbi
    let l9 := f8995ReitComponent reitPtp
    let l14 := f8995TiLimit taxableBeforeQbi netCapGain
    0 ≤ d ∧ d ≤ l5 + l9 ∧ d ≤ l14 := by
  have hl5 : 0 ≤ f8995QbiComponent totalQbi :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl9 : 0 ≤ f8995ReitComponent reitPtp :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl14 : 0 ≤ f8995TiLimit taxableBeforeQbi netCapGain :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  unfold f8995StandardDeduction
  omega

/-- Form 8995 Line 15 QBI deduction is always non-negative. -/
theorem f8995Deduction_nonneg (totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi : Int) :
    0 ≤ f8995Deduction totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi := by
  have hl5 : 0 ≤ f8995QbiComponent totalQbi :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl9 : 0 ≤ f8995ReitComponent reitPtp :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl14 : 0 ≤ f8995TiLimit taxableBeforeQbi netCapGain :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  unfold f8995Deduction
  dsimp only
  split
  · omega
  · split <;> omega

/-- When § 199A(i) active minimum does not apply, Line 15 is capped at both `l5 + l9` and `l14`. -/
theorem f8995Deduction_cap_when_no_active_min
    (totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi : Int)
    (hno : activeQbi < 100000) :
    let d := f8995Deduction totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi
    let l5 := f8995QbiComponent totalQbi
    let l9 := f8995ReitComponent reitPtp
    let l14 := f8995TiLimit taxableBeforeQbi netCapGain
    d ≤ l5 + l9 ∧ d ≤ l14 := by
  have hl5 : 0 ≤ f8995QbiComponent totalQbi :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl9 : 0 ≤ f8995ReitComponent reitPtp :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hl14 : 0 ≤ f8995TiLimit taxableBeforeQbi netCapGain :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  have hnot : ¬ (100000 ≤ activeQbi) := by omega
  unfold f8995Deduction
  simp only [hnot, ↓reduceIte]
  split <;> omega

/-- When active § 469(h) QBI is at least `$1,000`, § 199A(i) guarantees at least a `$400` deduction. -/
theorem f8995Deduction_active_min_floor
    (totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi : Int)
    (hact : 100000 ≤ activeQbi) :
    40000 ≤ f8995Deduction totalQbi reitPtp taxableBeforeQbi netCapGain activeQbi := by
  unfold f8995Deduction
  simp only [hact, not_true_eq_false, and_false, ↓reduceIte]
  omega

/-! ### Form 6251 Alternative Minimum Tax (exemption phase-out & 26%/28% two-tier brackets)

Primary sources: `congress.usc26.2026 §§ 55(b), 55(d)(2), 55(d)(4)`;
`congress.pl119-21.2025 § 70107` pp. 92–93; `irs.rp-25-32.2025 §§ 4.10–4.11` pp. 16–17;
`irs.dft.f6251.2026`; `irs.f6251.2025`; `irs.i6251.2025`. -/

/-- Form 6251 Line 5: AMT exemption phased out at `50%` above `phaseoutStart`. -/
def f6251Exemption (amtiRaw baseExemption phaseoutStart : Int) : Int :=
  let excess := max 0 (amtiRaw - phaseoutStart)
  let red := roundDollars (divRoundHalfAway (excess * 50) 100)
  max 0 (baseExemption - red)

/-- Form 6251 ordinary two-tier 26%/28% tentative minimum tax on AMT taxable excess.
    For TY2026: `breakpoint = 24450000, offset = 489000` (non-MFS) or
    `breakpoint = 12225000, offset = 244500` (MFS); both satisfy `offset * 50 = breakpoint`. -/
def f6251AmtOrdinaryTax (amtExcess breakpoint offset : Int) : Int :=
  let x := max 0 amtExcess
  if x ≤ breakpoint then
    roundDollars (divRoundHalfAway (x * 26) 100)
  else
    roundDollars (divRoundHalfAway (x * 28) 100 - offset)

/-- Form 6251 exemption is bounded in `[0, baseExemption]`. -/
theorem f6251Exemption_bounds (amtiRaw baseExemption phaseoutStart : Int)
    (hbase : 0 ≤ baseExemption) :
    let ex := f6251Exemption amtiRaw baseExemption phaseoutStart
    0 ≤ ex ∧ ex ≤ baseExemption := by
  have hred : 0 ≤ roundDollars (divRoundHalfAway (max 0 (amtiRaw - phaseoutStart) * 50) 100) :=
    roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  dsimp only [f6251Exemption]
  omega

/-- Form 6251 exemption is non-increasing in AMTI (phase-out anti-monotonicity). -/
theorem f6251Exemption_anti_mono_amti (amti₁ amti₂ baseExemption phaseoutStart : Int)
    (hle : amti₁ ≤ amti₂) :
    f6251Exemption amti₂ baseExemption phaseoutStart ≤
    f6251Exemption amti₁ baseExemption phaseoutStart := by
  dsimp only [f6251Exemption]
  have hm : roundDollars (divRoundHalfAway (max 0 (amti₁ - phaseoutStart) * 50) 100) ≤
      roundDollars (divRoundHalfAway (max 0 (amti₂ - phaseoutStart) * 50) 100) := by
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
    omega
  omega

private theorem amt_breakpoint_continuous {breakpoint offset : Int}
    (hbp : 0 ≤ breakpoint) (hoff : offset * 50 = breakpoint) :
    divRoundHalfAway (breakpoint * 28) 100 - offset =
    divRoundHalfAway (breakpoint * 26) 100 := by
  have heq : breakpoint * 28 = breakpoint * 26 + offset * 100 := by omega
  rw [heq]
  have hshift := divRoundHalfAway_add_mul_right (n := breakpoint * 26) (k := offset) (d := 100)
    (by omega) (by omega) (by omega)
  omega

/-- Form 6251 two-tier 26%/28% ordinary AMT is non-negative when `offset * 50 = breakpoint`. -/
theorem f6251AmtOrdinaryTax_nonneg (amtExcess breakpoint offset : Int)
    (hbp : 0 ≤ breakpoint) (hoff : offset * 50 = breakpoint) :
    0 ≤ f6251AmtOrdinaryTax amtExcess breakpoint offset := by
  unfold f6251AmtOrdinaryTax
  dsimp only
  split
  · exact roundDollars_nonneg (divRoundHalfAway_nonneg (by omega) (by omega))
  · have hcont := amt_breakpoint_continuous hbp hoff
    have hmono : divRoundHalfAway (breakpoint * 28) 100 ≤
        divRoundHalfAway (max 0 amtExcess * 28) 100 := by
      apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
      omega
    have hbp_nn : 0 ≤ divRoundHalfAway (breakpoint * 26) 100 :=
      divRoundHalfAway_nonneg (by omega) (by omega)
    exact roundDollars_nonneg (by omega)

/-- Form 6251 two-tier 26%/28% ordinary AMT is monotonically non-decreasing in AMT taxable excess. -/
theorem f6251AmtOrdinaryTax_mono (x₁ x₂ breakpoint offset : Int)
    (hbp : 0 ≤ breakpoint) (hoff : offset * 50 = breakpoint) (hle : x₁ ≤ x₂) :
    f6251AmtOrdinaryTax x₁ breakpoint offset ≤ f6251AmtOrdinaryTax x₂ breakpoint offset := by
  unfold f6251AmtOrdinaryTax
  dsimp only
  by_cases h1 : max 0 x₁ ≤ breakpoint
  · by_cases h2 : max 0 x₂ ≤ breakpoint
    · simp only [h1, h2, ↓reduceIte]
      apply roundDollars_mono
      apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
      omega
    · simp only [h1, h2, ↓reduceIte]
      apply roundDollars_mono
      have hcont := amt_breakpoint_continuous hbp hoff
      have h26 : divRoundHalfAway (max 0 x₁ * 26) 100 ≤
          divRoundHalfAway (breakpoint * 26) 100 := by
        apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
        omega
      have h28 : divRoundHalfAway (breakpoint * 28) 100 ≤
          divRoundHalfAway (max 0 x₂ * 28) 100 := by
        apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
        omega
      omega
  · have h2 : ¬ (max 0 x₂ ≤ breakpoint) := by omega
    simp only [h1, h2, ↓reduceIte]
    apply roundDollars_mono
    have h28 : divRoundHalfAway (max 0 x₁ * 28) 100 ≤
        divRoundHalfAway (max 0 x₂ * 28) 100 := by
      apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
      omega
    omega

/-! ### Form 8889 Health Savings Accounts (married family limit split conservation)

Primary sources: `congress.usc26.2026 § 223(b)(3), (b)(5)`;
`irs.rp-25-19.2025 §§ 2.01–2.02` pp. 1–2; `irs.i8889.2025` pp. 4–7; `irs.p969.2025` pp. 4–9. -/

/-- Form 8889 Line 6 married family pool split using taxpayer's agreed allocation. -/
def f8889FamilySplit (familyLimit allocTp : Int) : Int × Int :=
  let fl := max 0 familyLimit
  let tp := min (max 0 allocTp) fl
  (tp, fl - tp)

/-- Form 8889 Line 6 default 50/50 split when both spouses have HSA activity and no custom
    allocation override is set (preserving exact cents conservation). -/
def f8889DefaultHalfSplit (familyLimit : Int) : Int × Int :=
  let fl := max 0 familyLimit
  let half := divRoundHalfAway fl 2
  (half, fl - half)

/-- Form 8889 Line 13: personal HSA deduction (`min personal (max 0 (limit - employer))`). -/
def f8889Deduction (personalContrib employerContrib limit : Int) : Int :=
  min (max 0 personalContrib) (max 0 (max 0 limit - max 0 employerContrib))

/-- Form 8889 excess contributions after timely withdrawn excess (`max 0 (personal + employer - limit - timely)`). -/
def f8889Excess (personalContrib employerContrib limit timelyReturned : Int) : Int :=
  max 0 (max 0 personalContrib + max 0 employerContrib - max 0 limit - max 0 timelyReturned)

/-- Custom agreed family allocation conserves the shared family limit with non-negative shares. -/
theorem f8889FamilySplit_conservation (familyLimit allocTp : Int) (hfl : 0 ≤ familyLimit) :
    let (limitTp, limitSp) := f8889FamilySplit familyLimit allocTp
    limitTp + limitSp = familyLimit ∧ 0 ≤ limitTp ∧ 0 ≤ limitSp := by
  unfold f8889FamilySplit
  dsimp only
  omega

/-- Default 50/50 family allocation conserves the shared family limit with non-negative shares. -/
theorem f8889DefaultHalfSplit_conservation (familyLimit : Int) (hfl : 0 ≤ familyLimit) :
    let (limitTp, limitSp) := f8889DefaultHalfSplit familyLimit
    limitTp + limitSp = familyLimit ∧ 0 ≤ limitTp ∧ 0 ≤ limitSp := by
  unfold f8889DefaultHalfSplit
  dsimp only
  have hmax : max 0 familyLimit = familyLimit := by omega
  rw [hmax]
  have hh_nn : 0 ≤ divRoundHalfAway familyLimit 2 :=
    divRoundHalfAway_nonneg hfl (by omega)
  have hh_le : divRoundHalfAway familyLimit 2 ≤ familyLimit := by
    have hb := divRoundHalfAway_exact_nonneg hfl (by omega : 0 < (2 : Int))
    omega
  omega

/-- Excess HSA contributions are always non-negative. -/
theorem f8889Excess_nonneg (personalContrib employerContrib limit timelyReturned : Int) :
    0 ≤ f8889Excess personalContrib employerContrib limit timelyReturned := by
  unfold f8889Excess
  omega

/-- Form 8889 HSA deduction is bounded in `[0, limit]`. -/
theorem f8889Deduction_bounds (personalContrib employerContrib limit : Int) (hlim : 0 ≤ limit) :
    let ded := f8889Deduction personalContrib employerContrib limit
    0 ≤ ded ∧ ded ≤ limit := by
  unfold f8889Deduction
  dsimp only
  omega

/-! ### Form 8606 Nondeductible IRAs (pro-rata basis bounds)

Primary sources: `congress.usc26.2026 § 408(d)(2)`;
`irs.blank.f8606.2025` p. 1 Lines 1–15c; `irs.i8606.2025` pp. 8–13; `irs.p590b.2025` pp. 16–19. -/

/-- Form 8606 Line 10 basis ratio scaled by `scale` (`10^6` in engine, at least `10^3` required),
    clamped to `[0, scale]`. -/
def f8606BasisRatio (basis totalValue scale : Int) : Int :=
  if basis ≤ 0 ∨ totalValue ≤ 0 ∨ scale ≤ 0 then 0
  else min scale (max 0 (divRoundHalfAway (basis * scale) totalValue))

/-- Form 8606 Line 12 nontaxable portion of traditional IRA distributions (whole-dollar rounded
    in cents, matching `money()` in `crates/t4a-fed-2025/src/rules/mod.rs`). -/
def f8606ProRataNontaxable (basis yearEndValue distribution conversion scale : Int) : Int :=
  let b := max 0 basis
  let d := max 0 distribution
  let conv := max 0 conversion
  let denom := max 0 yearEndValue + d + conv
  let r := f8606BasisRatio b denom scale
  roundDollars (divRoundHalfAway (d * r) scale)

/-- Form 8606 Line 15a taxable portion of traditional IRA distributions (in cents). -/
def f8606ProRataTaxable (basis yearEndValue distribution conversion scale : Int) : Int :=
  max 0 (max 0 distribution - f8606ProRataNontaxable basis yearEndValue distribution conversion scale)

/-- Form 8606 Line 10 scaled basis ratio is always bounded in `[0, scale]`. -/
theorem f8606BasisRatio_bounds (basis totalValue scale : Int) (hscale : 0 ≤ scale) :
    let r := f8606BasisRatio basis totalValue scale
    0 ≤ r ∧ r ≤ scale := by
  unfold f8606BasisRatio
  dsimp only
  split <;> omega

/-- Form 8606 pro-rata nontaxable distribution satisfies `0 ≤ nontaxable ≤ distribution`
    for any whole-dollar non-negative distribution. -/
theorem f8606ProRata_bounds (basis yearEndValue distribution conversion scale : Int)
    (hdist : 0 ≤ distribution) (hwhole : distribution % 100 = 0) (hscale : 0 < scale) :
    let nt := f8606ProRataNontaxable basis yearEndValue distribution conversion scale
    0 ≤ nt ∧ nt ≤ distribution := by
  unfold f8606ProRataNontaxable
  dsimp only
  have hd_eq : max 0 distribution = distribution := by omega
  have hrb := f8606BasisRatio_bounds (max 0 basis)
    (max 0 yearEndValue + distribution + max 0 conversion) scale (by omega)
  rw [hd_eq]
  have hmul_nn : 0 ≤ distribution * f8606BasisRatio (max 0 basis)
      (max 0 yearEndValue + distribution + max 0 conversion) scale :=
    Int.mul_nonneg hdist hrb.1
  have hmul_le : distribution * f8606BasisRatio (max 0 basis)
      (max 0 yearEndValue + distribution + max 0 conversion) scale ≤ distribution * scale :=
    Int.mul_le_mul_of_nonneg_left hrb.2 hdist
  constructor
  · exact roundDollars_nonneg (divRoundHalfAway_nonneg hmul_nn hscale)
  · have hm := divRoundHalfAway_mono hmul_le hscale
    rw [divRoundHalfAway_mul_cancel distribution scale hscale] at hm
    have hrm := roundDollars_mono hm
    have hfix : roundDollars distribution = distribution := by
      have hk : distribution = (distribution / 100) * 100 := by omega
      unfold roundDollars
      rw [hk, divRoundHalfAway_mul_cancel (distribution / 100) 100 (by omega)]
    omega

/-- Form 8606 pro-rata split conservation: `nontaxable + taxable = distribution`
    for any whole-dollar non-negative distribution. -/
theorem f8606ProRata_conservation (basis yearEndValue distribution conversion scale : Int)
    (hdist : 0 ≤ distribution) (hwhole : distribution % 100 = 0) (hscale : 0 < scale) :
    let nt := f8606ProRataNontaxable basis yearEndValue distribution conversion scale
    let taxable := f8606ProRataTaxable basis yearEndValue distribution conversion scale
    nt + taxable = distribution := by
  have hb := f8606ProRata_bounds basis yearEndValue distribution conversion scale hdist hwhole hscale
  unfold f8606ProRataTaxable
  dsimp only
  omega

/-! ### Form 8880 Saver's Credit (bounds & anti-monotonicity in AGI)

Primary sources: `congress.usc26.2026 § 25B`; `congress.pl119-21.2025 § 70116` pp. 96–97;
`irs.n-25-67.2025` pp. 3–4; `irs.f8880.2025` p. 1. -/

/-- Form 8880 Saver's Credit AGI tier ceilings (inclusive upper bounds for 50%, 20%, and 10%). -/
structure SaversTiers where
  t50 : Int
  t20 : Int
  t10 : Int
  deriving Repr, BEq

def SaversTiers.valid (t : SaversTiers) : Prop :=
  t.t50 ≤ t.t20 ∧ t.t20 ≤ t.t10

/-- Form 8880 applicable credit rate percentage (`50`, `20`, `10`, or `0`). -/
def f8880RatePct (t : SaversTiers) (agi : Int) : Int :=
  if agi ≤ t.t50 then 50
  else if agi ≤ t.t20 then 20
  else if agi ≤ t.t10 then 10
  else 0

/-- Per-person Form 8880 Line 6 capped qualifying retirement contribution. -/
def f8880QualifyingContrib (contrib distributions maxPerPerson : Int) : Int :=
  min (max 0 (contrib - max 0 distributions)) (max 0 maxPerPerson)

/-- Form 8880 Line 10 tentative Saver's Credit rounded to whole dollars. -/
def f8880TentativeCredit (t : SaversTiers) (qualifyingTotal agi : Int) : Int :=
  roundDollars (divRoundHalfAway (max 0 qualifyingTotal * f8880RatePct t agi) 100)

/-- Form 8880 Line 12 Saver's Credit capped at tax liability limit (Line 11). -/
def f8880Credit (t : SaversTiers) (qualifyingTotal agi taxLimit : Int) : Int :=
  min (f8880TentativeCredit t qualifyingTotal agi) (max 0 taxLimit)

/-- Saver's Credit rate tier is non-increasing in AGI for ordered tier thresholds. -/
theorem f8880RatePct_anti_mono (t : SaversTiers) (ht : t.valid) (agi₁ agi₂ : Int)
    (hle : agi₁ ≤ agi₂) :
    f8880RatePct t agi₂ ≤ f8880RatePct t agi₁ := by
  rcases ht with ⟨_, _⟩
  unfold f8880RatePct
  split <;> split <;> omega

/-- Saver's Credit is bounded in `[0, min (50% of qualifying total) (max 0 taxLimit)]`. -/
theorem f8880Credit_bounds (t : SaversTiers) (qualifyingTotal agi taxLimit : Int) :
    let c := f8880Credit t qualifyingTotal agi taxLimit
    0 ≤ c ∧
    c ≤ roundDollars (divRoundHalfAway (max 0 qualifyingTotal * 50) 100) ∧
    c ≤ max 0 taxLimit := by
  have hrate_bounds : 0 ≤ f8880RatePct t agi ∧ f8880RatePct t agi ≤ 50 := by
    unfold f8880RatePct
    split <;> omega
  have htent_nn : 0 ≤ f8880TentativeCredit t qualifyingTotal agi := by
    unfold f8880TentativeCredit
    exact roundDollars_nonneg (divRoundHalfAway_nonneg (Int.mul_nonneg (by omega) hrate_bounds.1) (by omega))
  have htent_le : f8880TentativeCredit t qualifyingTotal agi ≤
      roundDollars (divRoundHalfAway (max 0 qualifyingTotal * 50) 100) := by
    unfold f8880TentativeCredit
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
    exact Int.mul_le_mul_of_nonneg_left hrate_bounds.2 (by omega)
  unfold f8880Credit
  omega

/-- Form 8880 Saver's Credit is non-increasing in AGI for ordered tier thresholds. -/
theorem f8880Credit_anti_mono_agi (t : SaversTiers) (ht : t.valid)
    (qualifyingTotal agi₁ agi₂ taxLimit : Int) (hle : agi₁ ≤ agi₂) :
    f8880Credit t qualifyingTotal agi₂ taxLimit ≤
    f8880Credit t qualifyingTotal agi₁ taxLimit := by
  have hr := f8880RatePct_anti_mono t ht agi₁ agi₂ hle
  have htent : f8880TentativeCredit t qualifyingTotal agi₂ ≤
      f8880TentativeCredit t qualifyingTotal agi₁ := by
    unfold f8880TentativeCredit
    apply roundDollars_mono
    apply divRoundHalfAway_mono _ (by omega : 0 < (100 : Int))
    exact Int.mul_le_mul_of_nonneg_left hr (by omega)
  unfold f8880Credit
  omega

end T4A.Spec
