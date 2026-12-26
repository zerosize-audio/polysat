/-!
# Proofs for polysat

The statements of `MATH_SPEC.md` that are about numbers, over the rationals. Every finite `f64`
is a rational, so they hold for the values that the code computes wherever its arithmetic is
exact. Rounding is not modelled.

Only Lean's core library is used.
-/

namespace Polysat

/-! ## Products and quotients -/

theorem mul_le_mul_left' {a b c : Rat} (h : a ≤ b) (hc : 0 ≤ c) : c * a ≤ c * b :=
  Rat.mul_le_mul_of_nonneg_left h hc

theorem mul_le_mul_right' {a b c : Rat} (h : a ≤ b) (hc : 0 ≤ c) : a * c ≤ b * c :=
  Rat.mul_le_mul_of_nonneg_right h hc

/-- `s / k ≤ c` if `s ≤ k * c` and `k` is positive. -/
theorem div_le_of_le_mul {s k c : Rat} (hk : 0 < k) (h : s ≤ k * c) : s / k ≤ c := by
  apply Rat.not_lt.mp
  intro hlt
  have h1 : c * k < s / k * k := Rat.mul_lt_mul_of_pos_right hlt hk
  have h2 : s / k * k = s := Rat.div_mul_cancel (Rat.ne_of_lt hk).symm
  have h3 : c * k = k * c := Rat.mul_comm c k
  rw [h2, h3] at h1
  exact absurd h (Rat.not_le.mpr h1)

/-- `c ≤ s / k` if `k * c ≤ s` and `k` is positive. -/
theorem le_div_of_mul_le {s k c : Rat} (hk : 0 < k) (h : k * c ≤ s) : c ≤ s / k := by
  apply Rat.not_lt.mp
  intro hlt
  have h1 : s / k * k < c * k := Rat.mul_lt_mul_of_pos_right hlt hk
  have h2 : s / k * k = s := Rat.div_mul_cancel (Rat.ne_of_lt hk).symm
  have h3 : c * k = k * c := Rat.mul_comm c k
  rw [h2, h3] at h1
  exact absurd h (Rat.not_le.mpr h1)

/-! ## Moving averages (`BoxAverage` in `src/ceiling.rs`) -/

/-- The sum of the last `k` values of `f` up to time `n`. -/
def boxSum (f : Int → Rat) (n : Int) : Nat → Rat
  | 0 => 0
  | k + 1 => boxSum f n k + f (n - k)

/-- The mean of the last `K` values. -/
def box (K : Nat) (f : Int → Rat) (n : Int) : Rat := boxSum f n K / K

theorem boxSum_le (f : Int → Rat) (n : Int) (c : Rat) :
    ∀ k : Nat, (∀ i : Nat, i < k → f (n - i) ≤ c) → boxSum f n k ≤ k * c := by
  intro k
  induction k with
  | zero => intro _; simp [boxSum]
  | succ k ih =>
    intro h
    have h1 := ih (fun i hi => h i (Nat.lt_succ_of_lt hi))
    have h2 := h k (Nat.lt_succ_self k)
    simp only [boxSum, Rat.natCast_add]
    grind

theorem boxSum_ge (f : Int → Rat) (n : Int) (c : Rat) :
    ∀ k : Nat, (∀ i : Nat, i < k → c ≤ f (n - i)) → k * c ≤ boxSum f n k := by
  intro k
  induction k with
  | zero => intro _; simp [boxSum]
  | succ k ih =>
    intro h
    have h1 := ih (fun i hi => h i (Nat.lt_succ_of_lt hi))
    have h2 := h k (Nat.lt_succ_self k)
    simp only [boxSum, Rat.natCast_add]
    grind

/-- A mean of values that are all at most `c` is at most `c`. -/
theorem box_le {K : Nat} (hK : 0 < K) {f : Int → Rat} {n : Int} {c : Rat}
    (h : ∀ i : Nat, i < K → f (n - i) ≤ c) : box K f n ≤ c :=
  div_le_of_le_mul (Rat.natCast_pos.mpr hK) (boxSum_le f n c K h)

/-- A mean of values that are all at least `c` is at least `c`. -/
theorem box_ge {K : Nat} (hK : 0 < K) {f : Int → Rat} {n : Int} {c : Rat}
    (h : ∀ i : Nat, i < K → c ≤ f (n - i)) : c ≤ box K f n :=
  le_div_of_mul_le (Rat.natCast_pos.mpr hK) (boxSum_ge f n c K h)

/-- The gain: four means of length `K` in a row. -/
def gain (K : Nat) (m : Int → Rat) : Int → Rat := box K (box K (box K (box K m)))

/-- The gain at `n` is at most `c` if the last `4 (K - 1) + 1` held values are. -/
theorem gain_le {K : Nat} (hK : 0 < K) {m : Int → Rat} {n : Int} {c : Rat}
    (h : ∀ i : Nat, i ≤ 4 * (K - 1) → m (n - i) ≤ c) : gain K m n ≤ c := by
  unfold gain
  apply box_le hK; intro i1 h1
  apply box_le hK; intro i2 h2
  apply box_le hK; intro i3 h3
  apply box_le hK; intro i4 h4
  have e : n - (i1 : Int) - i2 - i3 - i4 = n - ((i1 + i2 + i3 + i4 : Nat) : Int) := by omega
  rw [e]
  exact h _ (by omega)

/-- The gain is never negative if the held values are not. -/
theorem gain_nonneg {K : Nat} (hK : 0 < K) {m : Int → Rat} (n : Int)
    (h : ∀ k, 0 ≤ m k) : 0 ≤ gain K m n := by
  unfold gain
  apply box_ge hK; intro i1 _
  apply box_ge hK; intro i2 _
  apply box_ge hK; intro i3 _
  apply box_ge hK; intro i4 _
  exact h _

/-! ## The ceiling (`MATH_SPEC.md`, section 4) -/

/-- **The bound of the ceiling.** With

* `θ k` the threshold that belongs to `x k`, which may move with the settings,
* `ℓ k` a level that is at least `|x (k - 1)|`,
* `r k` a needed gain with `r k * ℓ k ≤ θ (k - 1)`,
* `e k` at most `r k` (the release),
* `m k` not negative and at most the last `D` values of `e` (the hold),
* four means of length `K` with `4 K ≤ D + 3`,

the gain times the input delayed by `D` stays within the threshold of that input. -/
theorem ceiling_bound {K D : Nat} (hK : 0 < K) (hD : 4 * K ≤ D + 3)
    {θ x ℓ r e m : Int → Rat}
    (level_pos : ∀ k, x (k - 1) ≤ ℓ k) (level_neg : ∀ k, -x (k - 1) ≤ ℓ k)
    (need : ∀ k, r k * ℓ k ≤ θ (k - 1))
    (release : ∀ k, e k ≤ r k)
    (hold : ∀ k (i : Nat), i < D → m k ≤ e (k - i)) (m_nonneg : ∀ k, 0 ≤ m k)
    (n : Int) :
    gain K m n * x (n - D) ≤ θ (n - D) ∧ -θ (n - D) ≤ gain K m n * x (n - D) := by
  have hg : gain K m n ≤ e (n - D + 1) := by
    apply gain_le hK
    intro i hi
    have hlt : D - 1 - i < D := by omega
    have := hold (n - i) (D - 1 - i) hlt
    have e' : n - (i : Int) - ((D - 1 - i : Nat) : Int) = n - D + 1 := by omega
    rw [e'] at this
    exact this
  have hg0 : 0 ≤ gain K m n := gain_nonneg hK n m_nonneg
  have hx1 := level_pos (n - D + 1)
  have hx2 := level_neg (n - D + 1)
  have e1 : n - (D : Int) + 1 - 1 = n - D := by omega
  rw [e1] at hx1 hx2
  have hL : 0 ≤ ℓ (n - D + 1) := by grind
  -- gain * ℓ ≤ e * ℓ ≤ r * ℓ ≤ θ
  have s1 : gain K m n * ℓ (n - D + 1) ≤ e (n - D + 1) * ℓ (n - D + 1) := mul_le_mul_right' hg hL
  have s2 : e (n - D + 1) * ℓ (n - D + 1) ≤ r (n - D + 1) * ℓ (n - D + 1) :=
    mul_le_mul_right' (release _) hL
  have s3 := need (n - D + 1)
  rw [e1] at s3
  have top : gain K m n * ℓ (n - D + 1) ≤ θ (n - D) := Rat.le_trans (Rat.le_trans s1 s2) s3
  have p1 : gain K m n * x (n - D) ≤ gain K m n * ℓ (n - D + 1) := mul_le_mul_left' hx1 hg0
  have p2 : gain K m n * -x (n - D) ≤ gain K m n * ℓ (n - D + 1) := mul_le_mul_left' hx2 hg0
  constructor
  · exact Rat.le_trans p1 top
  · grind

/-- The needed gain as the code computes it: `θ / ℓ` over the threshold, else 1. -/
def need (θ ℓ : Rat) : Rat := if θ < ℓ then θ / ℓ else 1

theorem need_mul_le {θ ℓ : Rat} (hθ : 0 ≤ θ) : need θ ℓ * ℓ ≤ θ := by
  unfold need
  split
  · next h =>
    have hl : 0 < ℓ := by grind
    rw [Rat.div_mul_cancel (Rat.ne_of_lt hl).symm]
    exact Rat.le_refl
  · next h => grind

theorem need_nonneg {θ ℓ : Rat} (hθ : 0 ≤ θ) : 0 ≤ need θ ℓ := by
  unfold need
  split
  · next h =>
    have hl : 0 < ℓ := by grind
    exact le_div_of_mul_le hl (by grind)
  · grind

theorem need_le_one {θ ℓ : Rat} (hθ : 0 ≤ θ) : need θ ℓ ≤ 1 := by
  unfold need
  split
  · next h =>
    have hl : 0 < ℓ := by grind
    exact div_le_of_le_mul hl (by grind)
  · grind

/-- The release as the code computes it. -/
def release (r e ρ : Rat) : Rat := if r ≤ e + (1 - e) * ρ then r else e + (1 - e) * ρ

theorem release_le (r e ρ : Rat) : release r e ρ ≤ r := by
  unfold release; split <;> grind

theorem release_nonneg {r e ρ : Rat} (hr : 0 ≤ r) (he : 0 ≤ e) (he1 : e ≤ 1) (hρ : 0 ≤ ρ) :
    0 ≤ release r e ρ := by
  unfold release
  have : 0 ≤ (1 - e) * ρ := Rat.mul_nonneg (by grind) hρ
  split <;> grind

theorem release_le_one {r e ρ : Rat} (hr : r ≤ 1) : release r e ρ ≤ 1 :=
  Rat.le_trans (release_le r e ρ) hr

/-- The vertex of the parabola through a peak `b` and its neighbours `a`, `c` is not below
the peak. The code uses it as the level when the curvature is negative. -/
theorem vertex_ge (a b c : Rat) (h : a - 2 * b + c < 0) :
    b ≤ b - (c - a) * (c - a) / (8 * (a - 2 * b + c)) := by
  have hk : 8 * (a - 2 * b + c) < 0 := by grind
  have hsq : 0 ≤ (c - a) * (c - a) := by
    rcases (Rat.le_total : 0 ≤ c - a ∨ c - a ≤ 0) with h0 | h0
    · exact Rat.mul_nonneg h0 h0
    · have h1 : 0 ≤ -(c - a) := by grind
      have h2 := Rat.mul_nonneg h1 h1
      grind
  have hq : (c - a) * (c - a) / (8 * (a - 2 * b + c)) ≤ 0 := by
    apply Rat.not_lt.mp
    intro hpos
    have h1 := (Rat.mul_neg_iff_of_pos_left hpos).mpr hk
    rw [Rat.div_mul_cancel (Rat.ne_of_lt hk)] at h1
    exact absurd hsq (Rat.not_le.mpr h1)
  grind

/-! ## The ceiling's delay (`ceiling_delay` in `src/verify_targets.rs`) -/

/-- The delay as the code computes it; `ratio - 1` is the code's `mask`, and `% ratio` its `& mask`. -/
def ceilingDelay (shortest fractional ratio : Nat) : Nat :=
  shortest + (ratio - 1 - (shortest + fractional + (ratio - 1)) % ratio)

/-- The delay is the smallest one, not below `shortest`, that makes the delay of the whole chain a
whole number of samples. -/
theorem ceilingDelay_spec (shortest fractional ratio : Nat) (hr : 0 < ratio) :
    shortest ≤ ceilingDelay shortest fractional ratio ∧
    ceilingDelay shortest fractional ratio < shortest + ratio ∧
    (ceilingDelay shortest fractional ratio + fractional) % ratio = 0 := by
  unfold ceilingDelay
  have hm : (shortest + fractional + (ratio - 1)) % ratio < ratio := Nat.mod_lt _ hr
  have hdm := Nat.div_add_mod (shortest + fractional + (ratio - 1)) ratio
  refine ⟨Nat.le_add_right _ _, by omega, ?_⟩
  have e : shortest + (ratio - 1 - (shortest + fractional + (ratio - 1)) % ratio) + fractional
      = ratio * ((shortest + fractional + (ratio - 1)) / ratio) := by omega
  rw [e, Nat.mul_mod_right]

/-! ## The band limit (`MATH_SPEC.md`, section 1) -/

/-- A curve of degree `2M - 1` at `M` times the sample rate, on a signal band-limited to `B`
with `B ≤ fs / 2`, folds nothing below `fs / 2`. Its highest component is at `(2M - 1) B`, and
what is at `f` folds to `M fs - f`. -/
theorem fold_floor {M fs B : Rat} (hM : 1 ≤ M) (hB : B ≤ fs / 2) :
    fs / 2 ≤ M * fs - (2 * M - 1) * B := by
  have h0 : 0 ≤ 2 * M - 1 := by grind
  have h1 : (2 * M - 1) * B ≤ (2 * M - 1) * (fs / 2) := mul_le_mul_left' hB h0
  have h2 : (2 * M - 1) * (fs / 2) = M * fs - fs / 2 := by grind
  grind

/-- With the whole band `fs / 2` it lands exactly on `fs / 2`. -/
theorem fold_floor_exact (M fs : Rat) : M * fs - (2 * M - 1) * (fs / 2) = fs / 2 := by grind

/-! ## The curve (`MATH_SPEC.md`, section 2) -/

/-- The blend of a straight line and a monotonic curve is monotonic. -/
theorem blend_mono {o : Rat} (ho : 0 ≤ o) (ho1 : o ≤ 1) {F : Rat → Rat}
    (hF : ∀ u v, u ≤ v → F u ≤ F v) {u v : Rat} (h : u ≤ v) :
    (1 - o) * u + o * F u ≤ (1 - o) * v + o * F v := by
  have h1 : (1 - o) * u ≤ (1 - o) * v := mul_le_mul_left' h (by grind)
  have h2 : o * F u ≤ o * F v := mul_le_mul_left' (hF u v h) ho
  grind

/-- A signal within `1 - |b|` stays inside the curve's domain after the shift by `b`. -/
theorem shift_in_range {u b t : Rat} (hb : -t ≤ b ∧ b ≤ t) (hu : -(1 - t) ≤ u ∧ u ≤ 1 - t) :
    -1 ≤ u + b ∧ u + b ≤ 1 := by
  constructor <;> grind

end Polysat
