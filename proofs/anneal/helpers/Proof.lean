module
prelude
public import Expected
import Init.Omega
import Init.Data.Nat.Bitwise.Lemmas
import Init.Data.BitVec.Lemmas
import Anneal.MirSymExec.V2
import Anneal.MirWp.Scalars

open Trusted.MirAst Trusted.MirSemantics Anneal.MirSymExec.V2 Anneal.MirWp

namespace Proof
open Spec

/-! ## Scalar arithmetic of the shipped body -/

theorem modIsize : intWidthModulus .isize = 18446744073709551616 := rfl

theorem toNat128 {n : Nat} (h : n < 18446744073709551616) :
    (BitVec.ofNat 128 n).toNat = n := by
  change n % (2 ^ 128) = n
  apply Nat.mod_eq_of_lt; omega

theorem truncU {n : Nat} (h : n < 18446744073709551616) :
    truncateBits .isize (BitVec.ofNat 128 n) = BitVec.ofNat 128 n :=
  truncateBits_of_toNat_lt (by rw [modIsize, toNat128 h]; exact h)

theorem andU {a b : Nat} (ha : a < 18446744073709551616) (hb : b < 18446744073709551616) :
    valBinOp? .bitAnd (usizeOf a) (usizeOf b) = some (usizeOf (Nat.land a b)) := by
  have hl : Nat.land a b < 18446744073709551616 := Nat.lt_of_le_of_lt Nat.and_le_left ha
  unfold valBinOp? usizeOf
  rw [evalBinOp_bitAnd_eq .isize false _ _ (by rw [modIsize, toNat128 ha]; exact ha)
    (by rw [modIsize, toNat128 hb]; exact hb), toNat128 ha, toNat128 hb, truncU hl]

theorem addU {a b : Nat} (ha : a < 18446744073709551616) (hb : b < 18446744073709551616) :
    valBinOp? .add (usizeOf a) (usizeOf b) = some (usizeOf ((a + b) % 18446744073709551616)) := by
  unfold valBinOp? usizeOf
  rw [evalBinOp_add_unsigned_eq .isize (by rw [modIsize, toNat128 ha]; exact ha)
    (by rw [modIsize, toNat128 hb]; exact hb), toNat128 ha, toNat128 hb, modIsize]
  rfl

theorem subU {a b : Nat} (ha : a < 18446744073709551616) (hb : b < 18446744073709551616) :
    valBinOp? .sub (usizeOf a) (usizeOf b) =
      some (usizeOf ((a + (18446744073709551616 - b)) % 18446744073709551616)) := by
  unfold valBinOp? usizeOf
  rw [evalBinOp_sub_unsigned_eq .isize (by rw [modIsize, toNat128 ha]; exact ha)
    (by rw [modIsize, toNat128 hb]; exact hb), toNat128 ha, toNat128 hb, modIsize]
  rfl

/-- `x & (2ᵏ - 1)` is `x mod 2ᵏ`. -/
theorem landMask (x k : Nat) : Nat.land x (Nat.pow 2 k - 1) = x % Nat.pow 2 k :=
  Nat.and_two_pow_sub_one_eq_mod x k

theorem pow62 : Nat.pow 2 62 = 4611686018427387904 := rfl

theorem pow_le {k : Nat} (hk : k ≤ 62) : Nat.pow 2 k ≤ 4611686018427387904 :=
  Nat.pow_le_pow_right (by decide) hk

/-! ## The value the shipped body computes, and what it means -/

/-- The result in the machine's arithmetic, for every input. -/
def delayR (s f m : Nat) : Nat :=
  (s + (m + (18446744073709551616 - Nat.land (((s + f) % 18446744073709551616 + m) % 18446744073709551616) m)) % 18446744073709551616) % 18446744073709551616

/-- In range nothing wraps: the result is `s + (m - (s + f + m) mod 2ᵏ)`. -/
theorem delayR_eq {s f k : Nat} (hs : s < 4611686018427387904) (hf : f < 4611686018427387904)
    (hk : k ≤ 62) :
    delayR s f (Nat.pow 2 k - 1)
      = s + (Nat.pow 2 k - 1 - (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k) := by
  have hn := pow_le hk
  have hpos : 0 < Nat.pow 2 k := Nat.two_pow_pos k
  have hc : (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k < Nat.pow 2 k := Nat.mod_lt _ hpos
  unfold delayR
  rw [Nat.mod_eq_of_lt (a := s + f) (by omega), Nat.mod_eq_of_lt (a := s + f + (Nat.pow 2 k - 1)) (by omega),
    landMask]
  have e : Nat.pow 2 k - 1 + (18446744073709551616 - (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k)
      = Nat.pow 2 k - 1 - (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k + 18446744073709551616 := by omega
  rw [e, Nat.add_mod_right, Nat.mod_eq_of_lt (a := Nat.pow 2 k - 1 - _) (by omega),
    Nat.mod_eq_of_lt (by omega)]

theorem delay_math {s f k : Nat} (hs : s < 4611686018427387904) (hf : f < 4611686018427387904)
    (hk : k ≤ 62) :
    s ≤ delayR s f (Nat.pow 2 k - 1) ∧ delayR s f (Nat.pow 2 k - 1) < s + Nat.pow 2 k ∧
      (delayR s f (Nat.pow 2 k - 1) + f) % Nat.pow 2 k = 0 := by
  have hpos : 0 < Nat.pow 2 k := Nat.two_pow_pos k
  have hc : (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k < Nat.pow 2 k := Nat.mod_lt _ hpos
  have hdm := Nat.div_add_mod (s + f + (Nat.pow 2 k - 1)) (Nat.pow 2 k)
  rw [delayR_eq hs hf hk]
  refine ⟨by omega, by omega, ?_⟩
  have e : s + (Nat.pow 2 k - 1 - (s + f + (Nat.pow 2 k - 1)) % Nat.pow 2 k) + f
      = Nat.pow 2 k * ((s + f + (Nat.pow 2 k - 1)) / Nat.pow 2 k) := by omega
  rw [e, Nat.mul_mod_right]

/-! ## Value typing -/

theorem ckU {n : Nat} (h : n < 18446744073709551616) :
    checkValV2 (usizeOf n) (.int .isize false) = true := by
  unfold usizeOf checkValV2 checkVal Val.ty?
  dsimp only
  have hwf : ScalarVal.wf ⟨.isize, false, BitVec.ofNat 128 n⟩ = true := by
    unfold ScalarVal.wf; dsimp only
    rw [truncU h]; exact beq_self_eq_true _
  rw [hwf]; rfl

/-- The inverse of `ckU`: a well-typed argument is such a number. -/
theorem int_inv {w : IntWidth} {m : Nat} (hw : intWidthModulus w = m) (hm : m ≤ 18446744073709551616)
    (hm0 : 0 < m) {v : Val} (h : checkValV2 v (.int w false) = true) :
    ∃ n, n < m ∧ v = .scalar ⟨w, false, BitVec.ofNat 128 n⟩ := by
  cases v with
  | scalar sv =>
    cases sv with
    | mk width signed bits =>
      have hwf : ScalarVal.wf ⟨width, signed, bits⟩ = true := by
        cases hW : ScalarVal.wf ⟨width, signed, bits⟩ with
        | true => rfl
        | false =>
          unfold checkValV2 checkVal Val.ty? at h
          dsimp only at h
          rw [hW] at h
          cases h
      have hty : MirTy.beq (.int width signed) (.int w false) = true := by
        unfold checkValV2 checkVal Val.ty? at h
        dsimp only at h
        rw [hwf] at h
        exact h
      have hws : width = w ∧ signed = false := by
        cases width <;> cases w <;> cases signed <;> first | exact ⟨rfl, rfl⟩ | cases hty
      obtain ⟨rfl, rfl⟩ := hws
      have hlt : bits.toNat < m := by
        have h2 := hwf
        unfold ScalarVal.wf at h2
        dsimp only at h2
        have h4 := toNat_truncateBits width bits
        rw [eq_of_beq h2, hw] at h4
        rw [h4]; exact Nat.mod_lt _ hm0
      refine ⟨bits.toNat, hlt, ?_⟩
      apply congrArg
      apply congrArg
      apply bitVec_eq_of_toNat_eq
      rw [toNat128 (by omega)]
  | boxPtr _ len => cases len <;> cases h
  | optionVal o => cases o <;> cases h
  | _ => cases h

theorem usize_inv {v : Val} (h : checkValV2 v (.int .isize false) = true) :
    ∃ n, n < 18446744073709551616 ∧ v = usizeOf n := int_inv modIsize (by decide) (by decide) h

/-! ## From a path tree to the contract -/

theorem evB {args : List Val} {base : MemoryState} {op : BinOp} {l r : SymValV2} {lv rv : Val}
    (hl : l.evalFrom args base = some lv) (hr : r.evalFrom args base = some rv) :
    (SymValV2.binOp op l r).evalFrom args base = valBinOp? op lv rv := by
  rw [SymValV2.evalFrom_binOp, hl, hr]

theorem exact_of_tree_total {p : Program} {defId : DefId} {body : Body}
    {q : Query} {cuts : SymCutConfigV2} {fuel : Nat} {tree : SymTreeV2} {out : TerminalOut}
    (hBody : Trusted.MirSemantics.getElem? p.bodies defId = some body)
    (hAdm : BodyStaticAdmittedV2 p body = true)
    (hValid : ValidEntryArgsV2 body q)
    (hNoRaw : tyListHasRawPtrV2 ((body.locals.drop 1).take body.argumentCount) = false)
    (hArgLen : ∀ k, k < body.argumentCount →
      ∃ v, Trusted.MirSemantics.getElem? q.args k = some v)
    (hExec : symExecTreeV2 body cuts fuel (initSymFrameV2 defId body) [] = .ok tree)
    (hHolds : SymTreeHoldsV2 (entryProgForBody p defId) q (fun o => o = out)
      (fun _ _ _ => False) (fun _ _ _ _ _ _ => False) tree) :
    WellFormedV2 (entryProgForBody p defId) q ∧
      BehaviorV2 (entryProgForBody p defId) q out ∧
      ¬ DivergesV2 (entryProgForBody p defId) q ∧
      ∀ post : TerminalOut → Prop, post out →
        SatisfiesPostV2 (entryProgForBody p defId) q post := by
  let ctx : BodyCtx := ⟨p, defId, body⟩
  have hInit := ctx.initStateV2_ok_frameV2 hBody hAdm hValid hNoRaw
  have hConc := initSymFrameV2_concretize (defId := defId) (cm := q.callerMem) hArgLen
  have hWf := initSymFrameV2_locals_wf defId body
  have hBody' : Trusted.MirSemantics.getElem? (entryProgForBody p defId).bodies defId =
      some body := hBody
  have hRuns := symExecTreeV2_sound hValid.1 (fun _ _ _ h => False.elim h)
    (fun _ _ _ _ _ _ h => False.elim h) hBody' rfl hWf hConc hExec hHolds
  let ⟨_, hExecProg⟩ := execProgV2_of_runsV2 hInit hRuns
  exact spec_and_behaviorV2_of_exec_eq hExecProg

/-- What `exact_of_tree_total` yields for the body `d`, arguments `args` and result `out`. -/
abbrev Exact (d : DefId) (args : List Val) (cm : CallerMemory) (out : Val) : Prop :=
  WellFormedV2 (entryProgForBody Captured.program d) ⟨args, cm⟩ ∧
    BehaviorV2 (entryProgForBody Captured.program d) ⟨args, cm⟩ (.returned ⟨out, cm⟩) ∧
    ¬ DivergesV2 (entryProgForBody Captured.program d) ⟨args, cm⟩ ∧
    ∀ post : TerminalOut → Prop, post (.returned ⟨out, cm⟩) →
      SatisfiesPostV2 (entryProgForBody Captured.program d) ⟨args, cm⟩ post

abbrev uTy : MirTy := .int .isize false
abbrev ck (v : SymValV2) (t : MirTy) : SymObligationV2 := .checkVal v t

/-! ## `aligned_delay` -/

abbrev eA : SymValV2 := .binOp .add (.arg 0) (.arg 1)
abbrev eB : SymValV2 := .binOp .add eA (.arg 2)
abbrev eC : SymValV2 := .binOp .bitAnd eB (.arg 2)
abbrev eD : SymValV2 := .binOp .sub (.arg 2) eC
abbrev eR : SymValV2 := .binOp .add (.arg 0) eD

abbrev delayTree : SymTreeV2 :=
  .ret uTy eR
    [ck (.arg 0) uTy, ck (.arg 2) uTy, ck (.arg 0) uTy, ck (.arg 1) uTy, ck eA uTy, ck (.arg 2) uTy,
      ck eB uTy, ck (.arg 2) uTy, ck eC uTy, ck eD uTy, ck eR uTy] .entry

set_option maxRecDepth 100000 in
theorem delayExec : symExecTreeV2 Captured.body_0 SymCutConfigV2.empty 200
    (initSymFrameV2 0 Captured.body_0) [] = .ok delayTree := rfl

set_option maxRecDepth 100000 in
theorem delay_exact (s f m : Nat) (hs : s < 18446744073709551616) (hf : f < 18446744073709551616) (hm : m < 18446744073709551616)
    (cm : CallerMemory) (hCM : validCallerMemory cm = true) :
    Exact 0 [usizeOf s, usizeOf f, usizeOf m] cm (usizeOf (delayR s f m)) := by
  refine exact_of_tree_total (p := Captured.program) (defId := 0) (body := Captured.body_0)
    rfl rfl ⟨hCM, ?_, rfl, rfl, rfl⟩ rfl ?_ delayExec ?_
  · change (checkValV2 (usizeOf s) uTy && (checkValV2 (usizeOf f) uTy &&
      (checkValV2 (usizeOf m) uTy && true))) = true
    rw [ckU hs, ckU hf, ckU hm]; rfl
  · intro j hj
    match j, hj with
    | 0, _ => exact ⟨_, rfl⟩
    | 1, _ => exact ⟨_, rfl⟩
    | 2, _ => exact ⟨_, rfl⟩
    | n + 3, h => exact absurd h (by change ¬ (n + 3 < 3); omega)
  · let args := [usizeOf s, usizeOf f, usizeOf m]
    let base := entryMemoryWithCaller cm
    have hW : 0 < 18446744073709551616 := by decide
    have hcm : Nat.land (((s + f) % 18446744073709551616 + m) % 18446744073709551616) m ≤ m := Nat.and_le_right
    have hA : eA.evalFrom args base = some (usizeOf ((s + f) % 18446744073709551616)) := by
      rw [evB rfl rfl, addU hs hf]
    have hB : eB.evalFrom args base = some (usizeOf (((s + f) % 18446744073709551616 + m) % 18446744073709551616)) := by
      rw [evB hA rfl, addU (Nat.mod_lt _ hW) hm]
    have hC : eC.evalFrom args base
        = some (usizeOf (Nat.land (((s + f) % 18446744073709551616 + m) % 18446744073709551616) m)) := by
      rw [evB hB rfl, andU (Nat.mod_lt _ hW) hm]
    have hD : eD.evalFrom args base = some (usizeOf
        ((m + (18446744073709551616 - Nat.land (((s + f) % 18446744073709551616 + m) % 18446744073709551616) m)) % 18446744073709551616)) := by
      rw [evB rfl hC, subU hm (by omega)]
    have hR : eR.evalFrom args base = some (usizeOf (delayR s f m)) := by
      rw [evB rfl hD, addU hs (Nat.mod_lt _ hW)]; rfl
    exact SymTreeHoldsV2.ret_entry
      ⟨⟨_, rfl, ckU hs⟩, ⟨_, rfl, ckU hm⟩, ⟨_, rfl, ckU hs⟩, ⟨_, rfl, ckU hf⟩,
        ⟨_, hA, ckU (Nat.mod_lt _ hW)⟩, ⟨_, rfl, ckU hm⟩, ⟨_, hB, ckU (Nat.mod_lt _ hW)⟩,
        ⟨_, rfl, ckU hm⟩, ⟨_, hC, ckU (by omega)⟩, ⟨_, hD, ckU (Nat.mod_lt _ hW)⟩,
        ⟨_, hR, ckU (Nat.mod_lt _ hW)⟩, trivial⟩ hCM hR rfl rfl rfl

/-! ## The claim -/

theorem total_of {d : DefId} {args : List Val} {out : Val} {ok : CallerMemory → TerminalOut → Prop}
    (h : ∀ cm, validCallerMemory cm = true → Exact d args cm out)
    (hok : ∀ cm, ok cm (.returned ⟨out, cm⟩)) : Total Captured.program d args ok :=
  fun cm hCM => ⟨(h cm hCM).2.2.1, ⟨_, (h cm hCM).2.1⟩, (h cm hCM).2.2.2 _ (hok cm)⟩

theorem args3 {t : MirTy} {args : List Val} (h : checkArgsMatchV2 args [t, t, t] = true) :
    ∃ a b c, args = [a, b, c] ∧ checkValV2 a t = true ∧ checkValV2 b t = true ∧
      checkValV2 c t = true := by
  match args, h with
  | [a, b, c], h =>
    change (checkValV2 a t && (checkValV2 b t && (checkValV2 c t && true))) = true at h
    simp only [Bool.and_eq_true, and_true] at h
    exact ⟨a, b, c, rfl, h.1, h.2.1, h.2.2⟩
  | [], h => cases h
  | [_], h =>
    change (_ && false) = true at h
    rw [Bool.and_false] at h; cases h
  | [_, _], h =>
    change (_ && (_ && false)) = true at h
    rw [Bool.and_false, Bool.and_false] at h; cases h
  | _ :: _ :: _ :: _ :: _, h =>
    change (_ && (_ && (_ && false))) = true at h
    rw [Bool.and_false, Bool.and_false, Bool.and_false] at h; cases h

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩
  · intro defId body hFound
    match defId, hFound with
    | 0, hFound =>
      have hEq : Captured.body_0 = body := Option.some.inj hFound
      subst hEq
      refine ⟨hFound, rfl, fun q hV _ => ?_⟩
      obtain ⟨args, cm⟩ := q
      obtain ⟨a, b, c, rfl, ha, hb, hc⟩ := args3 hV.2.1
      obtain ⟨s, hs, rfl⟩ := usize_inv ha
      obtain ⟨f, hf, rfl⟩ := usize_inv hb
      obtain ⟨m, hm, rfl⟩ := usize_inv hc
      exact (delay_exact s f m hs hf hm cm hV.1).1
    | _ + 1, hFound => cases hFound
  · refine ⟨rfl, fun s f k hs hf hk => ?_⟩
    rw [pow62] at hs hf
    have hn := pow_le hk
    exact total_of (delay_exact s f (Nat.pow 2 k - 1) (by omega) (by omega) (by omega))
      fun cm => ⟨rfl, delayR s f (Nat.pow 2 k - 1), rfl, delay_math hs hf hk⟩

end Proof
