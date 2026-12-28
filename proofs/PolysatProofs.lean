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

/-! ## Moving averages (`MovingAverage` in `src/average.rs`) -/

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

/-! ## The running sum (`MovingAverage::process`) -/

/-- Moving the window one step on: the new value comes in and the oldest goes out. -/
theorem boxSum_shift (f : Int → Rat) (n : Int) :
    ∀ k : Nat, boxSum f (n + 1) k + f (n + 1 - k) = f (n + 1) + boxSum f n k
  | 0 => by simp [boxSum]; grind
  | k + 1 => by
    have ih := boxSum_shift f n k
    have e1 : n + 1 - ((k + 1 : Nat) : Int) = n - k := by omega
    have e2 : n + 1 - ((0 : Nat) : Int) = n + 1 := by omega
    simp only [boxSum, e1]
    grind

/-- The sum before the sample at time `n`, as the code keeps it: either `sum += x - oldest`, or,
whenever `resync` says so, the sum of the window computed afresh. It starts as the sum of the
window before the first sample. -/
def sumRun (resync : Nat → Bool) (K : Nat) (f : Int → Rat) : Nat → Rat
  | 0 => boxSum f (-1) K
  | n + 1 => if resync n then boxSum f n K else sumRun resync K f n + (f n - f (n - K))

/-- **The running sum is the sum of the window**, whenever and however often it is resynced. -/
theorem sumRun_eq (resync : Nat → Bool) (K : Nat) (f : Int → Rat) :
    ∀ n : Nat, sumRun resync K f n = boxSum f ((n : Int) - 1) K
  | 0 => by simp [sumRun]
  | n + 1 => by
    have ih := sumRun_eq resync K f n
    have sh := boxSum_shift f ((n : Int) - 1) K
    have e1 : (n : Int) - 1 + 1 = n := by omega
    have e2 : ((n + 1 : Nat) : Int) - 1 = n := by omega
    rw [e1] at sh
    simp only [sumRun, e2]
    split
    · rfl
    · rw [ih]; grind

/-- A window of ones sums to its length: the state after `new` and `reset`. -/
theorem boxSum_ones (f : Int → Rat) (n : Int) :
    ∀ k : Nat, (∀ i : Nat, i < k → f (n - i) = 1) → boxSum f n k = k
  | 0, _ => by simp [boxSum]
  | k + 1, h => by
    have ih := boxSum_ones f n k (fun i hi => h i (Nat.lt_succ_of_lt hi))
    simp only [boxSum, ih, h k (Nat.lt_succ_self k), Rat.natCast_add]
    rfl

/-! ## The ring (`History::push` in `src/ring.rs`) -/

/-- The slots after `n` pushes of `x 0`, `x 1`, …: push `n` writes slot `n mod len`. -/
def ringRun {α : Type} (len : Nat) (fill : α) (x : Nat → α) : Nat → Nat → α
  | 0 => fun _ => fill
  | n + 1 => fun s => if s = n % len then x n else ringRun len fill x n s

/-- Each of the last `len` values is in the slot of its time. -/
theorem ring_holds {α : Type} {len : Nat} (hlen : 0 < len) (fill : α) (x : Nat → α) :
    ∀ n j, j < n → n ≤ j + len → ringRun len fill x n (j % len) = x j
  | 0, j, h, _ => absurd h (Nat.not_lt_zero j)
  | n + 1, j, hj, hw => by
    unfold ringRun
    split
    · next heq =>
      rcases Nat.lt_or_eq_of_le (Nat.le_of_lt_succ hj) with hlt | rfl
      · exfalso
        have hsub : (n - j) % len = 0 := Nat.sub_mod_eq_zero_of_mod_eq heq.symm
        have hdvd : len ∣ n - j := Nat.dvd_of_mod_eq_zero hsub
        have := Nat.le_of_dvd (by omega) hdvd
        omega
      · rfl
    · next hne =>
      rcases Nat.lt_or_eq_of_le (Nat.le_of_lt_succ hj) with hlt | rfl
      · exact ring_holds hlen fill x n j hlt (by omega)
      · exact absurd rfl hne

/-- **`push` returns the value stored `len` pushes ago.** Push `n` reads slot `n mod len` before
it writes there. -/
theorem ring_old {α : Type} {len : Nat} (hlen : 0 < len) (fill : α) (x : Nat → α) (n : Nat)
    (h : len ≤ n) : ringRun len fill x n (n % len) = x (n - len) := by
  have e : n % len = (n - len) % len := by
    have h1 : n = n - len + len := by omega
    have h2 : (n - len + len) % len = (n - len) % len := Nat.add_mod_right _ _
    rw [← h1] at h2; exact h2
  rw [e]
  exact ring_holds hlen fill x n (n - len) (by omega) (by omega)

/-- Before `len` pushes it returns what the ring was filled with. -/
theorem ring_fill {α : Type} (len : Nat) (fill : α) (x : Nat → α) :
    ∀ n s, n ≤ s → s < len → ringRun len fill x n s = fill
  | 0, _, _, _ => rfl
  | n + 1, s, hs, hl => by
    unfold ringRun
    split
    · next heq => rw [Nat.mod_eq_of_lt (by omega)] at heq; omega
    · exact ring_fill len fill x n s (by omega) hl

/-! ## The leveller (`MATH_SPEC.md`, section 4)

A gain made from an even power of the signal and a positive kernel, with nothing in its path that
depends on where the samples fall. -/

/-- `Σ_{k < n} φ k · f (t - k)`: a kernel applied to `f` at time `t`. -/
def kernelSum (φ : Nat → Rat) (f : Int → Rat) (t : Int) : Nat → Rat
  | 0 => 0
  | n + 1 => kernelSum φ f t n + φ n * f (t - n)

/-- A larger kernel gives a larger sum on a signal that is not negative. -/
theorem kernelSum_mono {φ ψ : Nat → Rat} {f : Int → Rat} {t : Int}
    (hf : ∀ k : Nat, 0 ≤ f (t - k)) (h : ∀ k, φ k ≤ ψ k) :
    ∀ n, kernelSum φ f t n ≤ kernelSum ψ f t n
  | 0 => Rat.le_refl
  | n + 1 => by
    have ih := kernelSum_mono hf h n
    have h1 : φ n * f (t - n) ≤ ψ n * f (t - n) := mul_le_mul_right' (h n) (hf n)
    simp only [kernelSum]
    grind

theorem kernelSum_scale (c : Rat) (K : Nat → Rat) (f : Int → Rat) (t : Int) :
    ∀ n, kernelSum (fun k => c * K k) f t n = c * kernelSum K f t n
  | 0 => by simp [kernelSum]
  | n + 1 => by
    have ih := kernelSum_scale c K f t n
    simp only [kernelSum, ih]
    grind

/-- **The majorant.** Let `f` be a power `x^(2p)` of a band-limited signal: it is not negative,
and some kernel `φ` reproduces it, `f t = Σ φ k · f (t - k)`, because `f` is band-limited too. If
`c` times a kernel `K` is at least `φ` everywhere, then `c · (K * f)` is at least `f`: a filtered
power that is never below the power itself. -/
theorem majorant {φ K : Nat → Rat} {c : Rat} {f : Int → Rat} {t : Int} {n : Nat}
    (hf : ∀ k : Nat, 0 ≤ f (t - k)) (reproduces : f t = kernelSum φ f t n)
    (dominates : ∀ k, φ k ≤ c * K k) : f t ≤ c * kernelSum K f t n := by
  rw [reproduces, ← kernelSum_scale]
  exact kernelSum_mono hf dominates n

/-- **The bound of the leveller**, in the `2p`-th powers. With `G = g^(2p)`, `X = x^(2p)` and
`s` the scaled, filtered power: if `G (1 + s) = 1` and `X ≤ s`, then `G X < 1`, so `|g x| < 1`. -/
theorem leveller_bound {G X s : Rat} (hG : G * (1 + s) = 1) (hX : X ≤ s) (hX0 : 0 ≤ X) :
    G * X < 1 := by
  have hs : 0 < 1 + s := by grind
  have hpos : 0 < G := by
    apply Rat.not_le.mp
    intro hle
    have := mul_le_mul_right' hle (Rat.le_of_lt hs)
    grind
  have h1 : G * X ≤ G * s := mul_le_mul_left' hX (Rat.le_of_lt hpos)
  grind

/-- **The bound of the leveller, for every input.** The shipped gain has the sample's own power
`X` in its sum: `G (1 + X + S) = 1` with `G = g^(2p)`, `X = x^(2p)` and `S ≥ 0` the scaled mean
power. Then `G X < 1`, so `|g x| < 1`, with no hypothesis on the signal. -/
theorem leveller_bound_always {G X S : Rat} (hG : G * (1 + X + S) = 1) (hX : 0 ≤ X) (hS : 0 ≤ S) :
    G * X < 1 :=
  leveller_bound (s := X + S) (by rw [← hG]; grind) (by grind) hX

/-- And it stays above zero, so the signal is never cut off: `0 < g^(2p)`. -/
theorem leveller_pos {G X S : Rat} (hG : G * (1 + X + S) = 1) (hX : 0 ≤ X) (hS : 0 ≤ S) : 0 < G := by
  have hs : 0 < 1 + X + S := by grind
  apply Rat.not_le.mp
  intro hle
  have := mul_le_mul_right' hle (Rat.le_of_lt hs)
  grind

/-- The mean power of the leveller is not negative: a positive kernel on a signal that is not
negative. With `leveller_bound_always` this covers the shipped sum, for any kernel length. -/
theorem kernelSum_nonneg {K : Nat → Rat} {f : Int → Rat} {t : Int}
    (hK : ∀ k, 0 ≤ K k) (hf : ∀ k : Nat, 0 ≤ f (t - k)) : ∀ n, 0 ≤ kernelSum K f t n
  | 0 => Rat.le_refl
  | n + 1 => by
    have ih := kernelSum_nonneg hK hf n
    have := Rat.mul_nonneg (hK n) (hf n)
    simp only [kernelSum]
    grind

/-- The leveller never raises the level: `g^(2p) ≤ 1`. -/
theorem leveller_le_one {G s : Rat} (hG : G * (1 + s) = 1) (hs : 0 ≤ s) : G ≤ 1 := by
  have hpos : 0 ≤ G := by
    apply Rat.not_lt.mp
    intro hlt
    have h1 : 0 < 1 + s := by grind
    have := mul_le_mul_right' (Rat.le_of_lt hlt) (Rat.le_of_lt h1)
    grind
  have := Rat.mul_nonneg hpos hs
  grind

/-- The power `x^(2p)` of a signal band-limited to `B`, taken at `M` times the rate `fs`, folds
nothing into the band `W` of the kernel if `2p B ≤ M fs - W`. -/
theorem power_fold {M fs B W p2 f : Rat} (budget : p2 * B ≤ M * fs - W) (hf : f ≤ p2 * B) :
    W ≤ M * fs - f := by grind

/-- The curve of degree `d` on a signal of band `B` times a gain of band `Wg` folds nothing
below `fc` if `d (B + Wg) ≤ M fs - fc`. -/
theorem curve_fold {M fs B Wg d fc f : Rat} (budget : d * (B + Wg) ≤ M * fs - fc)
    (hf : f ≤ d * (B + Wg)) : fc ≤ M * fs - f := by grind

/-! ## Detectors and smoothers (`MATH_SPEC.md`, sections 11.1 and 11.2)

The algebra of Theorems 1 and 2, in the frequency domain. A component of frequency `ν` sampled at
the rate `R` is the sequence `D zⁿ` with `z = e^(2πiν/R)`; `w` is `1/z`. -/

/-- `Σ_{k < n} F k`. -/
def fsum (F : Nat → Rat) : Nat → Rat
  | 0 => 0
  | n + 1 => fsum F n + F n

theorem fsum_zero {F : Nat → Rat} : ∀ n, (∀ k, k < n → F k = 0) → fsum F n = 0
  | 0, _ => rfl
  | n + 1, h => by
    have ih := fsum_zero n (fun k hk => h k (Nat.lt_succ_of_lt hk))
    simp only [fsum, ih, h n (Nat.lt_succ_self n)]
    grind

theorem fsum_mul_right (F : Nat → Rat) (c : Rat) : ∀ n, fsum (fun k => F k * c) n = fsum F n * c
  | 0 => by simp [fsum]
  | n + 1 => by
    have ih := fsum_mul_right F c n
    simp only [fsum, ih]
    grind

/-- **Theorem 1, for one component.** A smoother with the taps `h` on the sampled component
`D zⁿ` gives `H · D zⁿ`, where `H = Σ h k wᵏ` depends on the component through `w = 1/z` alone.
The sample `n - k` is `D zⁿ wᵏ`. -/
theorem smoother_on_component (h : Nat → Rat) (D zn w : Rat) (taps : Nat) :
    fsum (fun k => h k * (D * zn * w ^ k)) taps = fsum (fun k => h k * w ^ k) taps * (D * zn) := by
  rw [← fsum_mul_right]
  congr 1
  funext k
  grind

/-- **Images.** Two components with the same `z`, as `ν` and `ν + R` have, give the same samples
and so the same output: the smoother cannot tell them apart. -/
theorem images_coincide (h : Nat → Rat) (D zn w zn' w' : Rat) (taps : Nat)
    (hz : zn = zn') (hw : w = w') :
    fsum (fun k => h k * (D * zn * w ^ k)) taps = fsum (fun k => h k * (D * zn' * w' ^ k)) taps := by
  rw [hz, hw]

theorem fsum_add (F G : Nat → Rat) : ∀ n, fsum (fun k => F k + G k) n = fsum F n + fsum G n
  | 0 => by simp only [fsum]; grind
  | n + 1 => by
    have ih := fsum_add F G n
    simp only [fsum, ih]
    grind

theorem fsum_congr {F G : Nat → Rat} : ∀ n, (∀ k, k < n → F k = G k) → fsum F n = fsum G n
  | 0, _ => rfl
  | n + 1, h => by
    have ih := fsum_congr n (fun k hk => h k (Nat.lt_succ_of_lt hk))
    simp only [fsum, ih, h n (Nat.lt_succ_self n)]

/-- **Theorem 1, for any finite sum of components.** Each component `i`, sampled as `D i · zn i`
with `w i = 1/z`, comes out multiplied by its own `H (w i)`. -/
theorem smoother_on_sum (h : Nat → Rat) (D zn w : Nat → Rat) (taps : Nat) :
    ∀ parts : Nat,
      fsum (fun k => h k * fsum (fun i => D i * zn i * w i ^ k) parts) taps
        = fsum (fun i => fsum (fun k => h k * w i ^ k) taps * (D i * zn i)) parts
  | 0 => by
    simp only [fsum]
    exact fsum_zero taps (fun k _ => Rat.mul_zero _)
  | parts + 1 => by
    have ih := smoother_on_sum h D zn w taps parts
    have hc := smoother_on_component h (D parts) (zn parts) (w parts) taps
    simp only [fsum]
    rw [← ih, ← hc, ← fsum_add]
    apply fsum_congr
    intro k _
    grind

/-! ### Theorem 2, (a) ⇒ (b): a finite cosine sum is a polynomial in the cosine

`cos kt = T_k (cos t)` with the Chebyshev polynomial `T_k`. So "`φ (A cos t)` is a sum of
`cos kt` for `k ≤ N`" says `φ (A u) = Σ_{k ≤ N} c k · T_k u` for `u` in `[-1, 1]`. -/

/-- The Chebyshev polynomials, as functions: `T₀ = 1`, `T₁ = u`, `T_{k+2} = 2u T_{k+1} - T_k`. -/
def cheb : Nat → Rat → Rat
  | 0, _ => 1
  | 1, u => u
  | k + 2, u => 2 * u * cheb (k + 1) u - cheb k u

/-- `Σ_{j < n} p j · uʲ`: a polynomial with `n` coefficients, so of degree below `n`. -/
def poly (p : Nat → Rat) (n : Nat) (u : Rat) : Rat := fsum (fun j => p j * u ^ j) n

/-- `F` is a polynomial with `n` coefficients. -/
def IsPoly (n : Nat) (F : Rat → Rat) : Prop := ∃ p : Nat → Rat, ∀ u, F u = poly p n u

theorem IsPoly.add {n : Nat} {F G : Rat → Rat} (hF : IsPoly n F) (hG : IsPoly n G) :
    IsPoly n (fun u => F u + G u) := by
  obtain ⟨p, hp⟩ := hF
  obtain ⟨q, hq⟩ := hG
  refine ⟨fun j => p j + q j, fun u => ?_⟩
  show F u + G u = _
  rw [hp u, hq u]
  unfold poly
  rw [← fsum_add]
  exact fsum_congr n (fun k _ => by grind)

theorem IsPoly.smul {n : Nat} {F : Rat → Rat} (c : Rat) (hF : IsPoly n F) :
    IsPoly n (fun u => c * F u) := by
  obtain ⟨p, hp⟩ := hF
  refine ⟨fun j => p j * c, fun u => ?_⟩
  show c * F u = _
  rw [hp u]
  unfold poly
  rw [Rat.mul_comm, ← fsum_mul_right]
  exact fsum_congr n (fun k _ => by grind)

/-- One more coefficient, equal to zero. -/
theorem IsPoly.succ {n : Nat} {F : Rat → Rat} (hF : IsPoly n F) : IsPoly (n + 1) F := by
  obtain ⟨p, hp⟩ := hF
  refine ⟨fun j => if j < n then p j else 0, fun u => ?_⟩
  rw [hp u]
  unfold poly
  simp only [fsum, Nat.lt_irrefl, ite_false, Rat.zero_mul, Rat.add_zero]
  exact fsum_congr n (fun k hk => by simp [hk])

theorem IsPoly.mono {n m : Nat} {F : Rat → Rat} (hF : IsPoly n F) : ∀ d, n + d = m → IsPoly m F
  | 0, h => by rw [← h]; exact hF
  | d + 1, h => by
    have := (IsPoly.mono (m := n + d) hF d rfl).succ
    rw [← h]; exact this

/-- Multiplying by `u` moves every coefficient one place up. -/
theorem IsPoly.mul_u {n : Nat} {F : Rat → Rat} (hF : IsPoly n F) : IsPoly (n + 1) (fun u => u * F u) := by
  obtain ⟨p, hp⟩ := hF
  refine ⟨fun j => match j with | 0 => 0 | j + 1 => p j, fun u => ?_⟩
  show u * F u = _
  rw [hp u]
  unfold poly
  have shift : ∀ m, fsum (fun j => (match j with | 0 => 0 | j + 1 => p j : Rat) * u ^ j) (m + 1)
      = u * fsum (fun j => p j * u ^ j) m := by
    intro m
    induction m with
    | zero => simp [fsum]; grind
    | succ m ih =>
      rw [fsum, ih]
      simp only [fsum, Rat.pow_succ]
      grind
  exact (shift n).symm

/-- `T_k` is a polynomial of degree at most `k`, and so is `T_{k+1}` of degree at most `k + 1`. -/
theorem cheb_isPoly : ∀ k, IsPoly (k + 1) (cheb k) ∧ IsPoly (k + 2) (cheb (k + 1))
  | 0 => by
    refine ⟨⟨fun _ => 1, fun u => by simp only [cheb, poly, fsum, Rat.pow_zero]; grind⟩,
      ⟨fun j => if j = 1 then 1 else 0, fun u => by simp [cheb, poly, fsum]; grind⟩⟩
  | k + 1 => by
    obtain ⟨h0, h1⟩ := cheb_isPoly k
    refine ⟨h1, ?_⟩
    have a : IsPoly (k + 3) (fun u => 2 * (u * cheb (k + 1) u)) := (h1.mul_u).smul 2
    have b : IsPoly (k + 3) (fun u => -1 * cheb k u) := (h0.mono 2 rfl).smul (-1)
    obtain ⟨p, hp⟩ := a.add b
    exact ⟨p, fun u => by rw [← hp u]; simp only [cheb]; grind⟩

/-- A sum of `T_k` for `k < n` is a polynomial with `n` coefficients. -/
theorem chebSum_isPoly (c : Nat → Rat) : ∀ n, IsPoly n (fun u => fsum (fun k => c k * cheb k u) n)
  | 0 => ⟨fun _ => 0, fun u => by simp [fsum, poly]⟩
  | n + 1 => by
    have ih := (chebSum_isPoly c n).succ
    have last : IsPoly (n + 1) (fun u => c n * cheb n u) := ((cheb_isPoly n).1).smul (c n)
    obtain ⟨p, hp⟩ := ih.add last
    exact ⟨p, fun u => by rw [← hp u]; simp only [fsum]⟩

/-- **Theorem 2, (a) ⇒ (b).** If `φ (A cos t)` has no harmonic above the `N`-th, that is,
`φ (A u) = Σ_{k ≤ N} c k · T_k u` on `[-1, 1]`, then `φ (A u)` is a polynomial in `u` of degree at
most `N` there. -/
theorem no_high_harmonic_is_polynomial {φ : Rat → Rat} {A : Rat} {N : Nat} {c : Nat → Rat}
    (h : ∀ u, -1 ≤ u → u ≤ 1 → φ (A * u) = fsum (fun k => c k * cheb k u) (N + 1)) :
    ∃ p : Nat → Rat, ∀ u, -1 ≤ u → u ≤ 1 → φ (A * u) = poly p (N + 1) u := by
  obtain ⟨p, hp⟩ := chebSum_isPoly c (N + 1)
  exact ⟨p, fun u h1 h2 => by rw [h u h1 h2]; exact hp u⟩

/-! ### The same over any commutative ring

The statements above are over the rationals. Their algebra holds in every commutative ring, so in
the complex numbers, where `z = e^(2πiν/R)` lives, and in the reals, where `cos t` lives. -/

section AnyRing

open Lean.Grind

variable {α : Type} [CommRing α]

/-- `Σ_{k < n} F k` in a commutative ring. -/
def rsum (F : Nat → α) : Nat → α
  | 0 => 0
  | n + 1 => rsum F n + F n

theorem rsum_mul_right (F : Nat → α) (c : α) : ∀ n, rsum (fun k => F k * c) n = rsum F n * c
  | 0 => by simp only [rsum]; grind
  | n + 1 => by
    have ih := rsum_mul_right F c n
    simp only [rsum, ih]
    grind

/-- **Theorem 1 in any commutative ring.** With `w = 1/z` in the ring: the smoother multiplies the
sampled component `D zⁿ` by `H = Σ h k wᵏ`. For the complex numbers this is the statement about
sampled exponentials itself. -/
theorem smoother_on_component_ring (h : Nat → α) (D zn w : α) (taps : Nat) :
    rsum (fun k => h k * (D * zn * w ^ k)) taps = rsum (fun k => h k * w ^ k) taps * (D * zn) := by
  rw [← rsum_mul_right]
  congr 1
  funext k
  grind

/-- **The cosine identity, from the addition theorem alone.** Let `c k` be `cos kt` for a fixed
`t`. All that is used of the cosine is `c 0 = 1` and `cos (k+2)t = 2 cos t · cos (k+1)t - cos kt`.
Then `c k` is the Chebyshev recurrence started at `c 1`: `cos kt = T_k (cos t)`. -/
theorem cosine_is_chebyshev (c T : Nat → α) (c0 : c 0 = 1)
    (addition : ∀ k, c (k + 2) = 2 * c 1 * c (k + 1) - c k)
    (T0 : T 0 = 1) (T1 : T 1 = c 1) (recurrence : ∀ k, T (k + 2) = 2 * c 1 * T (k + 1) - T k) :
    ∀ k, c k = T k ∧ c (k + 1) = T (k + 1)
  | 0 => ⟨by rw [c0, T0], T1.symm⟩
  | k + 1 => by
    obtain ⟨h0, h1⟩ := cosine_is_chebyshev c T c0 addition T0 T1 recurrence k
    exact ⟨h1, by rw [addition k, recurrence k, h0, h1]⟩

end AnyRing

/-- `cheb` is that recurrence, so for every sequence `c` with `c 0 = 1` and the cosine's addition
theorem, `c k = cheb k (c 1)`. -/
theorem cosine_is_cheb (c : Nat → Rat) (c0 : c 0 = 1)
    (addition : ∀ k, c (k + 2) = 2 * c 1 * c (k + 1) - c k) (k : Nat) : c k = cheb k (c 1) :=
  (cosine_is_chebyshev c (fun k => cheb k (c 1)) c0 addition rfl rfl (fun _ => rfl) k).1

/-- **The corollary's image is the only one.** Frequencies in the span of `R` and `δ`, with `δ / R`
irrational, are pairs `(a, b)` standing for `a R + b δ`. With `f = (R + δ) / m`, harmonic `m'`
lies at `(m'/m, m'/m)`. If it is heard at `δ`, that is, `m' f - q R = δ`, then `m' = m`: no other
harmonic can cancel the image of harmonic `m`. -/
theorem image_unique {m m' q : Rat} (hm : 0 < m)
    (onR : m' / m - q = 0) (onδ : m' / m = 1) : m' = m ∧ q = 1 := by
  have h1 : m' / m * m = m' := Rat.div_mul_cancel (Rat.ne_of_lt hm).symm
  rw [onδ] at h1 onR
  constructor <;> grind

/-- And at `-δ` it is harmonic `-m`, the same component's other half. -/
theorem image_unique_neg {m m' q : Rat} (hm : 0 < m)
    (onR : m' / m - q = 0) (onδ : m' / m = -1) : m' = -m ∧ q = -1 := by
  have h1 : m' / m * m = m' := Rat.div_mul_cancel (Rat.ne_of_lt hm).symm
  rw [onδ] at h1 onR
  constructor <;> grind

/-- The coefficients of a product of two sums of exponentials: the first has frequencies in
`[-A, A]`, in units of a common fundamental. -/
def conv (A : Nat) (f g : Int → Rat) (n : Int) : Rat :=
  fsum (fun j => f ((j : Int) - A) * g (n - ((j : Int) - A))) (2 * A + 1)

/-- A product of a signal with frequencies up to `A` and one up to `B` has none beyond `A + B`. -/
theorem conv_band {A B : Nat} {f g : Int → Rat} (hg : ∀ i : Int, i < -(B : Int) ∨ (B : Int) < i → g i = 0)
    (n : Int) (hn : n < -((A : Int) + B) ∨ (A : Int) + B < n) : conv A f g n = 0 := by
  unfold conv
  apply fsum_zero
  intro j hj
  rw [hg (n - ((j : Int) - A)) (by omega), Rat.mul_zero]

/-- The coefficients of the `d`-th power of a signal with frequencies in `[-A, A]`. -/
def powerCoeff (A : Nat) (f : Int → Rat) : Nat → Int → Rat
  | 0 => fun n => if n = 0 then 1 else 0
  | d + 1 => conv A f (powerCoeff A f d)

/-- **Theorem 2, the direction that the leveller uses.** The `d`-th power of a signal with
frequencies up to `A` has none beyond `d A`: a polynomial detector of degree `d` widens the band
by `d` and no more. -/
theorem power_band (A : Nat) (f : Int → Rat) :
    ∀ (d : Nat) (n : Int), n < -((d * A : Nat) : Int) ∨ ((d * A : Nat) : Int) < n → powerCoeff A f d n = 0
  | 0, n, hn => by
    have : n ≠ 0 := by simp at hn; omega
    simp [powerCoeff, this]
  | d + 1, n, hn => by
    have e : (((d + 1) * A : Nat) : Int) = (A : Int) + ((d * A : Nat) : Int) := by
      rw [Nat.succ_mul]; omega
    rw [e] at hn
    exact conv_band (fun i hi => power_band A f d i hi) n hn

/-- **No image.** At `N` samples per period, a frequency `k` of the detector is heard at `j` if
`k - j` is a multiple of `N`. If the detector has nothing beyond `D`, and `D + W < N`, then the only
frequency heard within `W` is that frequency itself: nothing folds into the band of the control. -/
theorem no_image {N D W k j m : Int} (hk : -D ≤ k ∧ k ≤ D) (hj : -W ≤ j ∧ j ≤ W) (hN : D + W < N)
    (hfold : k - j = m * N) : k = j := by
  have hN0 : 0 ≤ N := by omega
  rcases Int.lt_trichotomy m 0 with hm | hm | hm
  · have h1 : m * N ≤ -1 * N := Int.mul_le_mul_of_nonneg_right (by omega) hN0
    omega
  · rw [hm, Int.zero_mul] at hfold; omega
  · have h1 : 1 * N ≤ m * N := Int.mul_le_mul_of_nonneg_right (by omega) hN0
    omega

/-! ## The leveller's delay (`aligned_delay` in `src/verify_targets.rs`) -/

/-- The delay as the code computes it; `ratio - 1` is the code's `mask`, and `% ratio` its `& mask`. -/
def alignedDelay (shortest fractional ratio : Nat) : Nat :=
  shortest + (ratio - 1 - (shortest + fractional + (ratio - 1)) % ratio)

/-- The delay is the smallest one, not below `shortest`, that makes the delay of the whole chain a
whole number of samples. -/
theorem alignedDelay_spec (shortest fractional ratio : Nat) (hr : 0 < ratio) :
    shortest ≤ alignedDelay shortest fractional ratio ∧
    alignedDelay shortest fractional ratio < shortest + ratio ∧
    (alignedDelay shortest fractional ratio + fractional) % ratio = 0 := by
  unfold alignedDelay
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
