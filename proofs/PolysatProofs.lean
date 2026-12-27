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

/-! ## The hold (`minima` in `Ceiling::process`)

A model of the queue that keeps the sliding minimum, front first. Each entry is the time of a
release value and the value. -/

abbrev Queue := List (Nat × Rat)

/-- `while back.value >= e { pop_back }`. -/
def popBack (e : Rat) : Queue → Queue
  | [] => []
  | p :: q =>
    match popBack e q with
    | [] => if e ≤ p.2 then [] else [p]
    | r :: rs => p :: r :: rs

/-- `while front.time + span <= n { pop_front }`. -/
def popFront (D n : Nat) (q : Queue) : Queue := q.dropWhile (fun p => decide (p.1 + D ≤ n))

/-- One call: pop from the back, push `(n, e)`, pop from the front. -/
def holdStep (D n : Nat) (e : Rat) (q : Queue) : Queue := popFront D n (popBack e q ++ [(n, e)])

/-- `front.map_or(1.0, value)`. -/
def floorOf : Queue → Rat
  | [] => 1
  | p :: _ => p.2

/-- The queue after the calls at times `0` to `n`, from an empty queue. -/
def holdRun (D : Nat) (e : Nat → Rat) : Nat → Queue
  | 0 => holdStep D 0 (e 0) []
  | n + 1 => holdStep D (n + 1) (e (n + 1)) (holdRun D e n)

theorem popBack_sublist (e : Rat) : ∀ q : Queue, (popBack e q).Sublist q
  | [] => List.Sublist.slnil
  | p :: q => by
    have ih := popBack_sublist e q
    unfold popBack
    split
    · next h =>
      split
      · exact List.nil_sublist _
      · exact (List.Sublist.cons_cons p (List.nil_sublist q))
    · next r rs h => rw [h] at ih; exact List.Sublist.cons_cons p ih

/-- What `popBack` removes is not below `e`. -/
theorem popBack_kept (e : Rat) : ∀ (q : Queue) (p : Nat × Rat), p ∈ q → p ∈ popBack e q ∨ e ≤ p.2
  | [], p, h => by cases h
  | a :: q, p, h => by
    unfold popBack
    split
    · next hq =>
      rcases List.mem_cons.mp h with rfl | hp
      · split
        · next he => exact Or.inr he
        · exact Or.inl (List.mem_singleton.mpr rfl)
      · rcases popBack_kept e q p hp with h1 | h1
        · rw [hq] at h1; cases h1
        · exact Or.inr h1
    · next r rs hq =>
      rcases List.mem_cons.mp h with rfl | hp
      · exact Or.inl (List.mem_cons_self)
      · rcases popBack_kept e q p hp with h1 | h1
        · rw [hq] at h1; exact Or.inl (List.mem_cons_of_mem _ h1)
        · exact Or.inr h1

/-- The values rise from the front to the back. -/
abbrev Rising (q : Queue) : Prop := q.Pairwise (fun a b => a.2 < b.2)

/-- In a rising queue, what `popBack` leaves is below `e`. -/
theorem popBack_lt (e : Rat) : ∀ q : Queue, Rising q → ∀ p ∈ popBack e q, p.2 < e
  | [], _, p, h => by cases h
  | a :: q, hr, p, h => by
    have hr' := List.pairwise_cons.mp hr
    have ih := popBack_lt e q hr'.2
    unfold popBack at h
    split at h
    · split at h
      · cases h
      · next he =>
        rw [List.mem_singleton.mp h]
        exact Rat.not_le.mp he
    · next r rs hq =>
      rw [← hq] at h
      rcases List.mem_cons.mp h with rfl | hp
      · have hrm : r ∈ popBack e q := by rw [hq]; exact List.mem_cons_self
        have h1 : p.2 < r.2 := hr'.1 r ((popBack_sublist e q).subset hrm)
        have h2 := ih r hrm
        grind
      · exact ih p hp

theorem mem_dropWhile_of_not {α : Type} (f : α → Bool) :
    ∀ (l : List α) (p : α), p ∈ l → f p = false → p ∈ l.dropWhile f
  | [], p, h, _ => by cases h
  | a :: l, p, h, hf => by
    rw [List.dropWhile_cons]
    split
    · next ha =>
      rcases List.mem_cons.mp h with rfl | hp
      · rw [hf] at ha; cases ha
      · exact mem_dropWhile_of_not f l p hp hf
    · exact h

theorem holdStep_rising {D n : Nat} {e : Rat} {q : Queue} (h : Rising q) :
    Rising (holdStep D n e q) := by
  unfold holdStep popFront
  refine List.Pairwise.sublist (List.dropWhile_sublist _) ?_
  refine List.pairwise_append.mpr ⟨List.Pairwise.sublist (popBack_sublist e q) h, ?_, ?_⟩
  · exact List.pairwise_singleton _ _
  · intro a ha b hb
    rw [List.mem_singleton.mp hb]
    exact popBack_lt e q h a ha

theorem holdRun_rising (D : Nat) (e : Nat → Rat) : ∀ n, Rising (holdRun D e n)
  | 0 => holdStep_rising List.Pairwise.nil
  | n + 1 => holdStep_rising (holdRun_rising D e n)

/-- The front of a rising queue is its least value. -/
theorem floorOf_le {q : Queue} (h : Rising q) {p : Nat × Rat} (hp : p ∈ q) : floorOf q ≤ p.2 := by
  cases q with
  | nil => cases hp
  | cons a t =>
    rcases List.mem_cons.mp hp with rfl | ht
    · exact Rat.le_refl
    · exact Rat.le_of_lt ((List.pairwise_cons.mp h).1 p ht)

/-- Every value of the window is matched by an entry that is no older and no larger. -/
def Covers (D : Nat) (e : Nat → Rat) (n : Nat) (q : Queue) : Prop :=
  ∀ j, j ≤ n → n < j + D → ∃ p ∈ q, j ≤ p.1 ∧ p.2 ≤ e j

theorem holdStep_covers {D : Nat} {e : Nat → Rat} {n : Nat} {q : Queue}
    (old : ∀ j, j < n → n < j + D → ∃ p ∈ q, j ≤ p.1 ∧ p.2 ≤ e j) :
    Covers D e n (holdStep D n (e n) q) := by
  intro j hj hw
  unfold holdStep popFront
  rcases Nat.lt_or_eq_of_le hj with hlt | rfl
  · obtain ⟨p, hp, hpj, hpe⟩ := old j hlt hw
    rcases popBack_kept (e n) q p hp with hk | hk
    · refine ⟨p, mem_dropWhile_of_not _ _ p (List.mem_append_left _ hk) ?_, hpj, hpe⟩
      exact decide_eq_false (by omega)
    · refine ⟨(n, e n), mem_dropWhile_of_not _ _ _ (List.mem_append_right _ (List.mem_singleton.mpr rfl)) ?_,
        Nat.le_of_lt hlt, Rat.le_trans hk hpe⟩
      exact decide_eq_false (by omega)
  · refine ⟨(j, e j), mem_dropWhile_of_not _ _ _ (List.mem_append_right _ (List.mem_singleton.mpr rfl)) ?_,
      Nat.le_refl _, Rat.le_refl⟩
    exact decide_eq_false (by omega)

theorem holdRun_covers (D : Nat) (e : Nat → Rat) : ∀ n, Covers D e n (holdRun D e n)
  | 0 => holdStep_covers (fun j hj _ => absurd hj (Nat.not_lt_zero j))
  | n + 1 => holdStep_covers (fun j hj hw => holdRun_covers D e n j (Nat.le_of_lt_succ hj) (by omega))

/-- **The floor is not above any release value of the last `D`.** -/
theorem floor_le (D : Nat) (e : Nat → Rat) (n j : Nat) (hj : j ≤ n) (hw : n < j + D) :
    floorOf (holdRun D e n) ≤ e j := by
  obtain ⟨p, hp, _, hpe⟩ := holdRun_covers D e n j hj hw
  exact Rat.le_trans (floorOf_le (holdRun_rising D e n) hp) hpe

/-- Every entry is a release value of its own time, and that time has come. -/
def Honest (e : Nat → Rat) (n : Nat) (q : Queue) : Prop := ∀ p ∈ q, p.1 ≤ n ∧ p.2 = e p.1

theorem holdStep_honest {D : Nat} {e : Nat → Rat} {n : Nat} {q : Queue}
    (h : ∀ p ∈ q, p.1 ≤ n ∧ p.2 = e p.1) : Honest e n (holdStep D n (e n) q) := by
  intro p hp
  unfold holdStep popFront at hp
  rcases List.mem_append.mp ((List.dropWhile_sublist _).subset hp) with h1 | h1
  · exact h p ((popBack_sublist (e n) q).subset h1)
  · rw [List.mem_singleton.mp h1]; exact ⟨Nat.le_refl _, rfl⟩

theorem holdRun_honest (D : Nat) (e : Nat → Rat) : ∀ n, Honest e n (holdRun D e n)
  | 0 => holdStep_honest (fun p hp => by cases hp)
  | n + 1 => holdStep_honest (fun p hp =>
      ⟨Nat.le_succ_of_le (holdRun_honest D e n p hp).1, (holdRun_honest D e n p hp).2⟩)

/-- **The floor is one of the last `D` release values.** With `floor_le`, it is their minimum. -/
theorem floor_attained {D : Nat} (hD : 0 < D) (e : Nat → Rat) (n : Nat) :
    ∃ j, j ≤ n ∧ n < j + D ∧ floorOf (holdRun D e n) = e j := by
  obtain ⟨p, hp, hpn, _⟩ := holdRun_covers D e n n (Nat.le_refl n) (by omega)
  have honest := holdRun_honest D e n
  have hstep : ∃ q, holdRun D e n = popFront D n q := by
    cases n with
    | zero => exact ⟨_, rfl⟩
    | succ m => exact ⟨_, rfl⟩
  obtain ⟨q, hq⟩ := hstep
  cases hrun : holdRun D e n with
  | nil => rw [hrun] at hp; cases hp
  | cons a t =>
    have ha := honest a (by rw [hrun]; exact List.mem_cons_self)
    refine ⟨a.1, ha.1, ?_, ha.2⟩
    have hd : q.dropWhile (fun p => decide (p.1 + D ≤ n)) = a :: t := by
      rw [← hrun, hq]; rfl
    have := List.head_dropWhile_not (p := fun p : Nat × Rat => decide (p.1 + D ≤ n)) (l := q)
      (by rw [hd]; exact List.cons_ne_nil a t)
    simp only [hd, List.head_cons] at this
    have h2 : ¬ a.1 + D ≤ n := by simpa using this
    omega

/-- **The hold of section 4, step 4, from the queue.** Let `e` be the release, equal to 1 before
the start and never above 1 or below 0. Then the floor that the queue gives is a held value `m`
as `ceiling_bound` asks for: not above any of the last `D` release values, and not negative. -/
theorem hold_of_queue {D : Nat} (hD : 0 < D) (e : Int → Rat)
    (before : ∀ k, k < 0 → e k = 1) (le_one : ∀ k, e k ≤ 1) (nonneg : ∀ k, 0 ≤ e k) :
    let m : Int → Rat := fun k =>
      if k < 0 then 1 else floorOf (holdRun D (fun i => e (i : Int)) k.toNat)
    (∀ k (i : Nat), i < D → m k ≤ e (k - i)) ∧ ∀ k, 0 ≤ m k := by
  intro m
  have att := fun n => floor_attained hD (fun i => e (i : Int)) n
  constructor
  · intro k i hi
    show (if k < 0 then 1 else floorOf (holdRun D (fun i => e (i : Int)) k.toNat)) ≤ e (k - i)
    split
    · next hk => rw [before (k - i) (by omega)]; exact Rat.le_refl
    · next hk =>
      rcases (Int.lt_or_le (k - i) 0) with hneg | hpos
      · rw [before (k - i) hneg]
        obtain ⟨j, _, _, hj⟩ := att k.toNat
        rw [hj]; exact le_one _
      · have := floor_le D (fun i => e (i : Int)) k.toNat (k - i).toNat (by omega) (by omega)
        have hc : (((k - i).toNat : Nat) : Int) = k - i := Int.toNat_of_nonneg hpos
        simp only [hc] at this
        exact this
  · intro k
    show 0 ≤ (if k < 0 then 1 else floorOf (holdRun D (fun i => e (i : Int)) k.toNat))
    split
    · decide
    · obtain ⟨j, _, _, hj⟩ := att k.toNat
      rw [hj]; exact nonneg _

/-! ## The running sum (`BoxAverage::process`) -/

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

/-! ## The leveller (`MATH_SPEC.md`, section 11)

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
