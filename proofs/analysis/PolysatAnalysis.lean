import Mathlib.Analysis.SpecialFunctions.Trigonometric.Basic
import Mathlib.Topology.Instances.Irrational
import Mathlib.Algebra.Polynomial.Degree.Lemmas
import Mathlib.Algebra.Polynomial.Eval.Degree

/-!
# The analysis behind section 11 of `MATH_SPEC.md`

`PolysatProofs.lean` proves the algebra of Theorems 1 and 2 on Lean's core library and takes three
facts from outside: that `cos kt = T_k (cos t)`, that a sampled sinusoid is a sum of two powers `zⁿ`
of a complex number that an image shares, and that a frequency for the corollary exists. This file
proves them on Mathlib.
-/

open Real

namespace PolysatAnalysis

/-- The Chebyshev polynomials, as in `PolysatProofs.lean`: `T₀ = 1`, `T₁ = u`,
`T_{k+2} = 2u T_{k+1} - T_k`. -/
noncomputable def cheb : ℕ → ℝ → ℝ
  | 0, _ => 1
  | 1, u => u
  | k + 2, u => 2 * u * cheb (k + 1) u - cheb k u

/-- The cosine's addition theorem, in the form the recurrence needs. -/
theorem cos_add_two (k : ℕ) (t : ℝ) :
    cos (((k + 2 : ℕ) : ℝ) * t) = 2 * cos t * cos (((k + 1 : ℕ) : ℝ) * t) - cos ((k : ℝ) * t) := by
  have h1 : ((k + 2 : ℕ) : ℝ) * t = ((k + 1 : ℕ) : ℝ) * t + t := by push_cast; ring
  have h2 : (k : ℝ) * t = ((k + 1 : ℕ) : ℝ) * t - t := by push_cast; ring
  rw [h1, h2, cos_add, cos_sub]
  ring

/-- **`cos kt = T_k (cos t)`.** -/
theorem cos_nat_mul_eq_cheb (t : ℝ) :
    ∀ k : ℕ, cos ((k : ℝ) * t) = cheb k (cos t) ∧ cos (((k + 1 : ℕ) : ℝ) * t) = cheb (k + 1) (cos t)
  | 0 => by simp [cheb]
  | k + 1 => by
    obtain ⟨h0, h1⟩ := cos_nat_mul_eq_cheb t k
    refine ⟨h1, ?_⟩
    rw [cos_add_two, h0, h1]
    rfl

/-- **A finite cosine sum is a sum of Chebyshev polynomials in the cosine.** Hypothesis (a) of
Theorem 2, as it is stated in `MATH_SPEC.md`, gives the hypothesis of
`Polysat.no_high_harmonic_is_polynomial`: for every `u` in `[-1, 1]`. -/
theorem cosine_sum_is_cheb_sum {φ : ℝ → ℝ} {A : ℝ} {N : ℕ} {c : ℕ → ℝ}
    (h : ∀ t : ℝ, φ (A * cos t) = ∑ k ∈ Finset.range (N + 1), c k * cos ((k : ℝ) * t)) :
    ∀ u : ℝ, -1 ≤ u → u ≤ 1 → φ (A * u) = ∑ k ∈ Finset.range (N + 1), c k * cheb k u := by
  intro u h1 h2
  obtain ⟨t, -, hu⟩ := Real.surjOn_cos ⟨h1, h2⟩
  have := h t
  rw [hu] at this
  rw [this]
  refine Finset.sum_congr rfl (fun k _ => ?_)
  rw [(cos_nat_mul_eq_cheb t k).1, hu]

open Polynomial in
/-- The Chebyshev polynomials as polynomials. -/
noncomputable def chebP : ℕ → ℝ[X]
  | 0 => 1
  | 1 => X
  | k + 2 => C 2 * X * chebP (k + 1) - chebP k

open Polynomial in
theorem chebP_eval (u : ℝ) :
    ∀ k : ℕ, (chebP k).eval u = cheb k u ∧ (chebP (k + 1)).eval u = cheb (k + 1) u
  | 0 => by simp [chebP, cheb]
  | k + 1 => by
    obtain ⟨h0, h1⟩ := chebP_eval u k
    refine ⟨h1, ?_⟩
    simp only [chebP, cheb, eval_sub, eval_mul, eval_C, eval_X, h0, h1]

open Polynomial in
theorem chebP_natDegree : ∀ k : ℕ, (chebP k).natDegree ≤ k ∧ (chebP (k + 1)).natDegree ≤ k + 1
  | 0 => by simp [chebP]
  | k + 1 => by
    obtain ⟨h0, h1⟩ := chebP_natDegree k
    refine ⟨h1, ?_⟩
    have hx : (C (2 : ℝ) * X * chebP (k + 1)).natDegree ≤ k + 2 := by
      refine (natDegree_mul_le).trans ?_
      have : (C (2 : ℝ) * X).natDegree ≤ 1 :=
        (natDegree_C_mul_le _ _).trans natDegree_X_le
      omega
    exact (natDegree_sub_le _ _).trans (max_le hx (by omega))

open Polynomial in
/-- **Theorem 2, (a) ⇒ (b), in full.** If `φ (A cos t)` is a sum of `cos kt` for `k ≤ N`, then on
`[-A, A]` the detector `φ` is a polynomial of degree at most `N`. -/
theorem no_high_harmonic_is_polynomial {φ : ℝ → ℝ} {A : ℝ} {N : ℕ} {c : ℕ → ℝ}
    (h : ∀ t : ℝ, φ (A * cos t) = ∑ k ∈ Finset.range (N + 1), c k * cos ((k : ℝ) * t)) :
    ∃ p : ℝ[X], p.natDegree ≤ N ∧ ∀ u : ℝ, -1 ≤ u → u ≤ 1 → φ (A * u) = p.eval u := by
  refine ⟨∑ k ∈ Finset.range (N + 1), C (c k) * chebP k, ?_, fun u h1 h2 => ?_⟩
  · refine natDegree_sum_le_of_forall_le _ _ (fun k hk => ?_)
    have hk' : k ≤ N := Nat.lt_succ_iff.mp (Finset.mem_range.mp hk)
    exact (natDegree_C_mul_le _ _).trans ((chebP_natDegree k).1.trans hk')
  · rw [cosine_sum_is_cheb_sum h u h1 h2, eval_finsetSum]
    refine Finset.sum_congr rfl (fun k _ => ?_)
    rw [eval_mul, eval_C, (chebP_eval u k).1]

/-- **An image has the same samples.** The complex exponential of frequency `ν + R`, sampled at
the rate `R`, is that of frequency `ν`: both are `zⁿ` with the same `z`. -/
theorem image_same_samples (ν R : ℝ) (hR : R ≠ 0) (n : ℤ) :
    Complex.exp (2 * π * Complex.I * ((ν + R) / R : ℝ) * n)
      = Complex.exp (2 * π * Complex.I * (ν / R : ℝ) * n) := by
  have hR' : (R : ℂ) ≠ 0 := by exact_mod_cast hR
  have e : (2 * π * Complex.I * ((ν + R) / R : ℝ) * n : ℂ)
      = 2 * π * Complex.I * (ν / R : ℝ) * n + n * (2 * π * Complex.I) := by
    push_cast
    field_simp
  rw [e, Complex.exp_add, Complex.exp_int_mul_two_pi_mul_I, mul_one]

/-- The samples of an exponential are the powers of one number: `e^(2πi ν n / R) = zⁿ` with
`z = e^(2πi ν / R)`. This is the `z` of `Polysat.smoother_on_component_ring`. -/
theorem samples_are_powers (ν R : ℝ) (n : ℕ) :
    Complex.exp (2 * π * Complex.I * (ν / R : ℝ) * n)
      = Complex.exp (2 * π * Complex.I * (ν / R : ℝ)) ^ n := by
  rw [← Complex.exp_natCast_mul]
  congr 1
  ring

/-- A sampled cosine is half the sum of two such exponentials, of frequencies `ν` and `-ν`. -/
theorem cosine_is_two_exponentials (θ : ℝ) :
    ((cos θ : ℝ) : ℂ) = (Complex.exp (θ * Complex.I) + Complex.exp (-θ * Complex.I)) / 2 := by
  rw [Complex.ofReal_cos, Complex.cos]

/-- **The frequency of the corollary exists.** Let the smoother's response `H` be continuous with
`H 0 ≠ 0`, and let harmonic `m` be above `R / B`. Then there is a `δ ≠ 0` within `W` at which `H`
does not vanish, with `δ / R` irrational, such that the sine of frequency `(R + δ) / m` is below `B`.
Its harmonic `m` lies at `R + δ` and is heard at `δ`. -/
theorem image_frequency_exists {H : ℝ → ℝ} (hH : Continuous H) (h0 : H 0 ≠ 0) {R B W m : ℝ}
    (hR : 0 < R) (hB : 0 < B) (hW : 0 < W) (hm : R / B < m) :
    ∃ δ : ℝ, δ ≠ 0 ∧ |δ| ≤ W ∧ H δ ≠ 0 ∧ Irrational (δ / R) ∧ (R + δ) / m ≤ B := by
  have hmpos : 0 < m := lt_trans (div_pos hR hB) hm
  have hmB : R < m * B := by
    have := (div_lt_iff₀ hB).mp hm
    linarith
  -- `H` does not vanish near 0.
  have hopen : IsOpen {δ : ℝ | H δ ≠ 0} := isOpen_ne_fun hH continuous_const
  obtain ⟨ε, hε, hball⟩ := Metric.isOpen_iff.mp hopen 0 h0
  -- A margin that keeps `δ` within `W`, inside that neighbourhood, and the sine below `B`.
  set η := min ε (min W (m * B - R)) with hη
  have hηpos : 0 < η := lt_min hε (lt_min hW (by linarith))
  obtain ⟨ξ, hξ, hξ0, hξ1⟩ := exists_irrational_btwn (show (0 : ℝ) < η / R from div_pos hηpos hR)
  refine ⟨ξ * R, ?_, ?_, ?_, ?_, ?_⟩
  · exact mul_ne_zero hξ0.ne' hR.ne'
  · have h1 : ξ * R < η := by
      have := (lt_div_iff₀ hR).mp hξ1
      linarith
    have h2 : 0 < ξ * R := mul_pos hξ0 hR
    rw [abs_of_pos h2]
    exact (h1.trans_le ((min_le_right _ _).trans (min_le_left _ _))).le
  · have h1 : ξ * R < η := (lt_div_iff₀ hR).mp hξ1
    have h2 : 0 < ξ * R := mul_pos hξ0 hR
    apply hball
    rw [Metric.mem_ball, Real.dist_eq, sub_zero, abs_of_pos h2]
    exact h1.trans_le (min_le_left _ _)
  · rw [mul_div_assoc, div_self hR.ne', mul_one]
    exact hξ
  · have h1 : ξ * R < η := (lt_div_iff₀ hR).mp hξ1
    have h3 : η ≤ m * B - R := (min_le_right _ _).trans (min_le_right _ _)
    rw [div_le_iff₀ hmpos]
    linarith

end PolysatAnalysis
