module
prelude
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

/-! Contract of the integer helper of the audio path, `src/verify_targets.rs`. -/

/-- A Rust `usize` runtime value holding the natural number `n`. -/
def usizeOf (n : Nat) : Val := .scalar ⟨.isize, false, BitVec.ofNat 128 n⟩

/-- `aligned_delay(shortest, fractional, 2ᵏ - 1)` yields `d` with
* `shortest ≤ d` (the window of the leveller reaches the sample that it is centred on),
* `d < shortest + 2ᵏ` (no later than it has to be), and
* `(d + fractional) mod 2ᵏ = 0` (the whole chain delays by a whole number of samples). -/
def delayOk (shortest fractional k : Nat) (cm : CallerMemory) : TerminalOut → Prop
  | .returned out =>
    out.callerMem = cm ∧
    ∃ d : Nat, out.ret = usizeOf d ∧ shortest ≤ d ∧ d < shortest + Nat.pow 2 k ∧
      (d + fractional) % Nat.pow 2 k = 0
  | .unwound _ => False
  | .aborted _ => False

/-- Body `defId` of `p` terminates on `args` from any caller memory, returns, never faults, and
its outcome satisfies `ok`. -/
noncomputable def Total (p : Program) (defId : DefId) (args : List Val)
    (ok : CallerMemory → TerminalOut → Prop) : Prop :=
  ∀ cm : CallerMemory, validCallerMemory cm = true →
    ¬ DivergesV2 (entryProgForBody p defId) ⟨args, cm⟩ ∧
    (∃ out, BehaviorV2 (entryProgForBody p defId) ⟨args, cm⟩ out) ∧
    SatisfiesPostV2 (entryProgForBody p defId) ⟨args, cm⟩ (ok cm)

/-- The body `defId` exists and is the function named `name`. -/
noncomputable def Named (p : Program) (defId : DefId) (name : String) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies defId with
  | none => False
  | some body => body.identity = name

/-- The contract, for `shortest`, `fractional` below 2⁶² and every ratio `2ᵏ` up to 2⁶². -/
noncomputable def helpersPost (p : Program) : Prop :=
  Named p 0 "rust-path-v1::aligned_delay" ∧
    ∀ s f k : Nat, s < Nat.pow 2 62 → f < Nat.pow 2 62 → k ≤ 62 →
      Total p 0 [usizeOf s, usizeOf f, usizeOf (Nat.pow 2 k - 1)] (delayOk s f k)

/-- Safe `fn`: no caller precondition. -/
def safetyPre (_identity : String) (_q : Query) : Prop := True

noncomputable def specs : SpecsV2 := ⟨safetyPre, helpersPost⟩

end Spec

end
