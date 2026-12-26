-- Proof of `stock_addition_fits` (verification/anneal/src/lib.rs) against the captured
-- MIR in `Captured.program` and the specification in `Spec.specs`.
--
-- Restrictions honored here (Anneal's theory tactic allowlist): only the allowed tactics,
-- no extra Init imports. Integer and natural bounds are discharged with explicit core
-- lemmas and `decide` on closed literals.
module
prelude
public import Expected
import Anneal.MirWp
import Anneal.InitLemmas
import Anneal.LinearArith

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.InitLemmas Anneal.LinearArith

/-! ## Constants and basic bit-vector facts -/

private theorem mod_i32 : intWidthModulus .i32 = 4294967296 := rfl
private theorem half_i32 : intWidthHalfModulus .i32 = 2147483648 := rfl
private theorem mod_i64 : intWidthModulus .i64 = 18446744073709551616 := rfl
private theorem half_i64 : intWidthHalfModulus .i64 = 9223372036854775808 := rfl

/-- `BitVec.ofNat` reads back as its value modulo `2 ^ w`. -/
private theorem toNat_ofNat_eq (w n : Nat) : (BitVec.ofNat w n).toNat = n % 2 ^ w := rfl

/-- A bit pattern fixed by `truncateBits w` lies below the modulus of `w`. -/
private theorem toNat_lt_of_trunc {w : IntWidth} {b : BitVec 128}
    (h : truncateBits w b = b) : b.toNat < intWidthModulus w := by
  have h1 := toNat_truncateBits w b
  rw [h] at h1
  rw [h1]
  exact Nat.mod_lt _ (intWidth_modulus_pos w)

private theorem lt32 {b : BitVec 128} (h : truncateBits .i32 b = b) :
    b.toNat < 4294967296 := by
  have h1 := toNat_lt_of_trunc h
  rw [mod_i32] at h1
  exact h1

/-! ## Int helpers (Anneal's public order lemmas; Init's Int order lemmas are not admitted) -/

/-- Decoded `i32` values lie in `[-2^31, 2^31 - 1]`, with closed `≤` bounds. -/
private theorem dec32 (b : BitVec 128) (hb : b.toNat < 4294967296) :
    Int.negSucc 2147483647 ≤ decodeScalar ⟨.i32, true, b⟩ ∧
      decodeScalar ⟨.i32, true, b⟩ ≤ 2147483647 := by
  have hL : b.toNat < intWidthModulus .i32 := by rw [mod_i32]; exact hb
  cases Nat.lt_or_ge b.toNat 2147483648 with
  | inl h =>
    have hH : b.toNat < intWidthHalfModulus .i32 := by rw [half_i32]; exact h
    rw [decodeScalar_signed_of_lt_half hH]
    have hn : b.toNat ≤ 2147483647 := Nat.le_of_lt_succ h
    exact ⟨int_negSucc_le_ofNat 2147483647 b.toNat, (int_ofNat_le_iff b.toNat 2147483647).mpr hn⟩
  | inr h =>
    have hG : intWidthHalfModulus .i32 ≤ b.toNat := by rw [half_i32]; exact h
    rw [decodeScalar_signed_of_ge_half hG hL]
    have hk : intWidthModulus .i32 - b.toNat - 1 ≤ 2147483647 := by
      rw [mod_i32]
      exact Nat.le_trans (Nat.sub_le_sub_right (Nat.sub_le_sub_left h 4294967296) 1) (by decide)
    exact ⟨(int_negSucc_le_negSucc_iff 2147483647 _).mpr hk,
      int_le_trans (int_negSucc_le_ofNat _ 0) (by decide)⟩

/-- An integer in `[-2^63, 2^63 - 1]` survives `truncateBits .i64` of its `bvOfInt` encoding. -/
private theorem decode_i64_wrap (z : Int)
    (hlo : Int.negSucc 9223372036854775807 ≤ z) (hhi : z ≤ 9223372036854775807) :
    decodeScalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128 z)⟩ = z := by
  cases z with
  | ofNat n =>
    have hn : n ≤ 9223372036854775807 := (int_ofNat_le_iff n 9223372036854775807).mp hhi
    have hn' : n < 9223372036854775808 := Nat.lt_of_le_of_lt hn (by decide)
    have hv : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat = n := by
      rw [truncateBits_bvOfInt_ofNat_toNat, mod_i64]
      exact Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le hn' (by decide))
    have hH : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat < intWidthHalfModulus .i64 := by
      rw [hv, half_i64]
      exact hn'
    rw [decodeScalar_signed_of_lt_half hH, hv]
  | negSucc m =>
    have hm : m ≤ 9223372036854775807 := (int_negSucc_le_negSucc_iff 9223372036854775807 m).mp hlo
    have hm1 : m + 1 ≤ 9223372036854775808 :=
      Nat.succ_le_of_lt (Nat.lt_of_le_of_lt hm (by decide))
    have hmlt : m < 18446744073709551616 := Nat.lt_of_le_of_lt hm (by decide)
    have hmod0 : Nat.mod m 18446744073709551616 = m := Nat.mod_eq_of_lt hmlt
    have hv : (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat
        = 18446744073709551616 - (m + 1) := by
      rw [truncateBits_bvOfInt_negSucc_toNat, mod_i64, hmod0]
    have hH : intWidthHalfModulus .i64 ≤ (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat := by
      rw [hv, half_i64]
      exact Nat.le_trans (by decide) (Nat.sub_le_sub_left hm1 18446744073709551616)
    have hL : (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat < intWidthModulus .i64 := by
      rw [hv, mod_i64]
      exact Nat.sub_lt (by decide) (Nat.succ_pos m)
    rw [decodeScalar_signed_of_ge_half hH hL, hv, mod_i64,
      nat_sub_sub_self (Nat.le_trans hm1 (by decide : (9223372036854775808 : Nat) ≤ 18446744073709551616)),
      Nat.add_sub_cancel]

/-- `i32 as i64` on a signed scalar: the value is kept and the encoding is fixed by truncation. -/
private theorem cast_i32_i64 (b : BitVec 128) (hb : b.toNat < 4294967296) :
    ∃ y : BitVec 128,
      evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, y⟩) ∧
      decodeScalar ⟨.i64, true, y⟩ = decodeScalar ⟨.i32, true, b⟩ ∧
      truncateBits .i64 y = y := by
  cases Nat.lt_or_ge b.toNat 2147483648 with
  | inl h =>
    have hH32 : b.toNat < intWidthHalfModulus .i32 := by rw [half_i32]; exact h
    have hT : (truncateBits .i64 b).toNat = b.toNat := by
      rw [toNat_truncateBits, mod_i64]
      exact Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le hb (by decide))
    have hH64 : (truncateBits .i64 b).toNat < intWidthHalfModulus .i64 := by
      rw [hT, half_i64]
      exact Nat.lt_of_lt_of_le h (by decide)
    refine ⟨truncateBits .i64 b, evalIntToIntCast_signed_of_nonneg .i32 .i64 true hH32, ?_,
      truncateBits_idem .i64 b⟩
    rw [decodeScalar_signed_of_lt_half hH64, decodeScalar_signed_of_lt_half hH32, hT]
  | inr h =>
    have hG : intWidthHalfModulus .i32 ≤ b.toNat := by rw [half_i32]; exact h
    have hL : b.toNat < intWidthModulus .i32 := by rw [mod_i32]; exact hb
    have hpos : 1 ≤ 4294967296 - b.toNat := Nat.sub_pos_of_lt hb
    have hmod : Nat.mod (4294967296 - b.toNat - 1) 18446744073709551616
        = 4294967296 - b.toNat - 1 :=
      Nat.mod_eq_of_lt (Nat.lt_of_le_of_lt
        (Nat.le_trans (Nat.sub_le (4294967296 - b.toNat) 1) (Nat.sub_le 4294967296 b.toNat))
        (by decide))
    have hA : 4294967296 - b.toNat ≤ 2147483648 := Nat.sub_le_sub_left h 4294967296
    have hvS : 18446744073709551616 - (4294967296 - b.toNat) < 18446744073709551616 :=
      Nat.sub_lt (by decide) (Nat.sub_pos_of_lt hb)
    have hv63 : 9223372036854775808 ≤ 18446744073709551616 - (4294967296 - b.toNat) :=
      Nat.le_trans (by decide) (Nat.sub_le_sub_left hA 18446744073709551616)
    have hle : 4294967296 - b.toNat ≤ 18446744073709551616 :=
      Nat.le_trans (Nat.sub_le _ _) (by decide)
    have hyN : (BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))).toNat
        = 18446744073709551616 - (4294967296 - b.toNat) := by
      rw [toNat_ofNat_eq]
      exact Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le hvS (by decide))
    have hL64 : (BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))).toNat
        < intWidthModulus .i64 := by
      rw [hyN, mod_i64]
      exact hvS
    have hG64 : intWidthHalfModulus .i64
        ≤ (BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))).toNat := by
      rw [hyN, half_i64]
      exact hv63
    refine ⟨BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat)), ?_, ?_, ?_⟩
    · rw [evalIntToIntCast_signed_of_neg .i32 .i64 true hG hL, mod_i32, mod_i64, hmod,
        Nat.sub_add_cancel hpos]
    · rw [decodeScalar_signed_of_ge_half hG64 hL64, decodeScalar_signed_of_ge_half hG hL, hyN,
        mod_i64, mod_i32, nat_sub_sub_self hle]
    · exact truncateBits_of_toNat_lt hL64

/-! ## Scalar write helpers -/

private theorem write_int (w : IntWidth) (s : Bool) (ls : List LocalSlot) (idx : LocalId)
    (b : BitVec 128) (hT : truncateBits w b = b) (old : Option Val) (ls' : List LocalSlot)
    (hOld : Trusted.MirSemantics.getElem? ls idx = some (.immediate old))
    (hSet : setElem? ls idx (.immediate (some (.scalar ⟨w, s, b⟩))) = some ls') :
    writePlace ls entryMemory idx (.int w s) (.scalar ⟨w, s, b⟩) = .ok (ls', entryMemory) := by
  have hCheck : checkVal (.scalar ⟨w, s, b⟩) (.int w s) = true :=
    checkVal_int_iff.mpr ⟨b, rfl, hT⟩
  unfold writePlace
  rw [ite_bool_false (by rw [hCheck]; rfl), hOld, hSet]

private theorem write_bool (ls : List LocalSlot) (idx : LocalId) (bv : Bool)
    (ls' : List LocalSlot) (old : Option Val)
    (hOld : Trusted.MirSemantics.getElem? ls idx = some (.immediate old))
    (hSet : setElem? ls idx (.immediate (some (.bool bv))) = some ls') :
    writePlace ls entryMemory idx .bool (.bool bv) = .ok (ls', entryMemory) := by
  have hCheck : checkVal (.bool bv) .bool = true := checkVal_bool_iff.mpr ⟨bv, rfl⟩
  unfold writePlace
  rw [ite_bool_false (by rw [hCheck]; rfl), hOld, hSet]

/-! ## Argument shape -/

private theorem valid_stock_args (a b c : BitVec 128)
    (ha : truncateBits .i32 a = a) (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c) :
    ValidEntryArgs Captured.body_0
      [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩] := by
  unfold ValidEntryArgs
  change checkArgsMatch [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩,
      .scalar ⟨.i32, true, c⟩] [.int .i32 true, .int .i32 true, .int .i32 true] = true
  rw [checkArgsMatch_cons_iff]
  refine ⟨_, _, rfl, checkVal_int_iff.mpr ⟨a, rfl, ha⟩, ?_⟩
  rw [checkArgsMatch_cons_iff]
  refine ⟨_, _, rfl, checkVal_int_iff.mpr ⟨b, rfl, hb⟩, ?_⟩
  rw [checkArgsMatch_cons_iff]
  exact ⟨_, _, rfl, checkVal_int_iff.mpr ⟨c, rfl, hc⟩, rfl⟩

/-! ## Slot values and shorthands for the symbolic trace -/

/-- An uninitialized immediate slot. -/
private def sNil : LocalSlot := .immediate none

/-- A dead slot. -/
private def sDead : LocalSlot := .dead

private def sI32 (v : BitVec 128) : LocalSlot := .immediate (some (.scalar ⟨.i32, true, v⟩))

private def sI64 (v : BitVec 128) : LocalSlot := .immediate (some (.scalar ⟨.i64, true, v⟩))

private def sBool (v : Bool) : LocalSlot := .immediate (some (.bool v))

/-- The `i64` encoding of the decoded sum `a + b`. -/
@[reducible] private noncomputable def wAB (a b : BitVec 128) : BitVec 128 :=
  truncateBits .i64 (bvOfInt 128 (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))

/-- The `i64` encoding of the decoded sum `a + b + c`. -/
@[reducible] private noncomputable def wABC (a b c : BitVec 128) : BitVec 128 :=
  truncateBits .i64 (bvOfInt 128
    (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩))

/-! ## Range and decoding facts, one declaration each -/

private theorem sum2_range (a b : BitVec 128) (ha : truncateBits .i32 a = a)
    (hb : truncateBits .i32 b = b) :
    Int.negSucc 9223372036854775807 ≤ decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ ∧
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ ≤ 9223372036854775807 := by
  have hXb := dec32 a (lt32 ha)
  have hYb := dec32 b (lt32 hb)
  exact ⟨int_le_trans (by decide) (int_add_le_add hXb.1 hYb.1),
    int_le_trans (int_add_le_add hXb.2 hYb.2) (by decide)⟩

private theorem sum3_range (a b c : BitVec 128) (ha : truncateBits .i32 a = a)
    (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c) :
    Int.negSucc 9223372036854775807 ≤
        decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ ∧
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩
        ≤ 9223372036854775807 := by
  have hXb := dec32 a (lt32 ha)
  have hYb := dec32 b (lt32 hb)
  have hZb := dec32 c (lt32 hc)
  exact ⟨int_le_trans (by decide) (int_add_le_add (int_add_le_add hXb.1 hYb.1) hZb.1),
    int_le_trans (int_add_le_add (int_add_le_add hXb.2 hYb.2) hZb.2) (by decide)⟩

private theorem dec_wrap2 (a b : BitVec 128) (ha : truncateBits .i32 a = a)
    (hb : truncateBits .i32 b = b) :
    decodeScalar ⟨.i64, true, wAB a b⟩ = decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ :=
  decode_i64_wrap _ (sum2_range a b ha hb).1 (sum2_range a b ha hb).2

private theorem dec_wrap3 (a b c : BitVec 128) (ha : truncateBits .i32 a = a)
    (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c) :
    decodeScalar ⟨.i64, true, wABC a b c⟩ =
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ :=
  decode_i64_wrap _ (sum3_range a b c ha hb hc).1 (sum3_range a b c ha hb hc).2

private theorem const_dec :
    decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩ = 2147483647 := by
  have hCt : truncateBits .i64 (BitVec.ofNat 128 2147483647) = BitVec.ofNat 128 2147483647 :=
    truncateBits_of_toNat_lt (by decide)
  rw [hCt, decodeScalar_signed_of_lt_half
    (show (BitVec.ofNat 128 2147483647).toNat < intWidthHalfModulus .i64 by decide)]
  decide

/-- An assignment that succeeds at the statement level: the destination is a plain local, the
rvalue evaluates to `val`, and the write succeeds. -/
private theorem evalStatement_assign_ok (body : Body) (frame : FrameState) (mem : MemoryState)
    (cm : CallerMemory) (dst : Place) (rv : Rvalue) (dstTy : MirTy) (val : Val)
    (ls1 ls2 : List LocalSlot) (mem1 mem2 : MemoryState)
    (hDst : dst.projection = []) (hTy : Trusted.MirSemantics.getElem? body.locals dst.localId = some dstTy)
    (hR : evalRvalue body.locals frame.locals mem dstTy rv = .ok (val, ls1, mem1))
    (hW : writePlace ls1 mem1 dst.localId dstTy val = .ok (ls2, mem2)) :
    evalStatement body frame mem cm (.assign dst rv) =
      .step { frames := [{ frame with stmtIdx := frame.stmtIdx + 1, locals := ls2 }],
              callerMem := cm, mem := mem2 } := by
  have hE : (!dst.projection.isEmpty) = false := by rw [hDst]; rfl
  unfold evalStatement
  dsimp only
  rw [hE, ite_eq_right (show ¬ ((false : Bool) = true) by decide), hTy]
  dsimp only
  rw [hR]
  dsimp only
  rw [hW]

/-! ## Statement steps (each its own declaration, so heartbeats are per step) -/

/-- Statement 4: `_7 = copy _1`. -/
private theorem st4 (a b c : BitVec 128) (ha : truncateBits .i32 a = a) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 4 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 5 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead]) := by
  have hW := write_int .i32 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead]
    7 a ha none [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead] rfl rfl
  change (match writePlace _ entryMemory 7 (.int .i32 true) (.scalar ⟨.i32, true, a⟩) with
    | .error k => StepResult.fault k
    | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 5, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
  rw [hW]
  rfl

/-- Statement 5: `_6 = cast(move _7) as i64`. -/
private theorem st5 (a b c x : BitVec 128)
    (hX : evalIntToIntCast (.scalar ⟨.i32, true, a⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, x⟩))
    (hXt : truncateBits .i64 x = x) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 5 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 6 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sNil, sDead, sDead, sDead, sDead]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead] entryMemory
      (.int .i64 true) (.cast .intToInt (.move ⟨7, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, x⟩,
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, a⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead], entryMemory)) = _
    rw [hX]
  have hW := write_int .i64 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead]
    6 x hXt none [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sNil, sDead, sDead, sDead, sDead] rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 5, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    ⟨6, []⟩ (.cast .intToInt (.move ⟨7, []⟩) (.int .i64 true)) (.int .i64 true) (.scalar ⟨.i64, true, x⟩) [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead] [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sNil, sDead, sDead, sDead, sDead] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 5, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sI32 a, sDead, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    (.assign ⟨6, []⟩ (.cast .intToInt (.move ⟨7, []⟩) (.int .i64 true)))) = _
  rw [hE]
  rfl

/-- Statement 9: `_9 = copy _2`. -/
private theorem st9 (a b c x : BitVec 128) (hb : truncateBits .i32 b = b) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 9 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead]) =
      .step (mkState 0 10 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead]) := by
  have hW := write_int .i32 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead]
    9 b hb none [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead] rfl rfl
  change (match writePlace _ entryMemory 9 (.int .i32 true) (.scalar ⟨.i32, true, b⟩) with
    | .error k => StepResult.fault k
    | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 10, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
  rw [hW]
  rfl

/-- Statement 10: `_8 = cast(move _9) as i64`. -/
private theorem st10 (a b c x y : BitVec 128)
    (hY : evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, y⟩))
    (hYt : truncateBits .i64 y = y) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 10 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead]) =
      .step (mkState 0 11 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sNil, sDead, sDead]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead] entryMemory
      (.int .i64 true) (.cast .intToInt (.move ⟨9, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, y⟩,
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead], entryMemory)) = _
    rw [hY]
  have hW := write_int .i64 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead]
    8 y hYt none [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sNil, sDead, sDead] rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 10, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead] } entryMemory ⟨[]⟩
    ⟨8, []⟩ (.cast .intToInt (.move ⟨9, []⟩) (.int .i64 true)) (.int .i64 true) (.scalar ⟨.i64, true, y⟩) [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead] [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sNil, sDead, sDead] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 10, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sI32 b, sDead, sDead] } entryMemory ⟨[]⟩
    (.assign ⟨8, []⟩ (.cast .intToInt (.move ⟨9, []⟩) (.int .i64 true)))) = _
  rw [hE]
  rfl

/-- Statement 12: `_5 = Add(move _6, move _8)` on `i64`. -/
private theorem st12 (a b c x y : BitVec 128)
    (hXd : decodeScalar ⟨.i64, true, x⟩ = decodeScalar ⟨.i32, true, a⟩)
    (hYd : decodeScalar ⟨.i64, true, y⟩ = decodeScalar ⟨.i32, true, b⟩) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 12 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead]) =
      .step (mkState 0 13 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sNil, sDead, sDead, sDead]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead] entryMemory
      (.int .i64 true) (.binaryOp .add (.move ⟨6, []⟩) (.move ⟨8, []⟩)) =
      .ok (.scalar ⟨.i64, true, wAB a b⟩,
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sNil, sDead, sDead, sDead], entryMemory) := by
    have hL : evalPrimitiveOperand Captured.body_0.locals
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead] entryMemory
        (.move ⟨6, []⟩) = .ok (.scalar ⟨.i64, true, x⟩,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sI64 y, sDead, sDead, sDead], entryMemory) := rfl
    have hR2 : evalPrimitiveOperand Captured.body_0.locals
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sI64 y, sDead, sDead, sDead] entryMemory
        (.move ⟨8, []⟩) = .ok (.scalar ⟨.i64, true, y⟩,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sNil, sDead, sDead, sDead], entryMemory) := rfl
    unfold evalRvalue
    dsimp only
    rw [hL]
    dsimp only
    rw [hR2]
    dsimp only
    rw [evalBinOp_add_eq .i64 true x y, hXd, hYd]
  have hW := write_int .i64 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sNil, sDead, sDead, sDead]
    5 (wAB a b) (truncateBits_idem .i64 (bvOfInt 128 (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))) none
    [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sNil, sDead, sDead, sDead] rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 12, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    ⟨5, []⟩ (.binaryOp .add (.move ⟨6, []⟩) (.move ⟨8, []⟩)) (.int .i64 true) (.scalar ⟨.i64, true, wAB a b⟩) [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sNil, sDead, sDead, sDead] [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sNil, sDead, sDead, sDead] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 12, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    (.assign ⟨5, []⟩ (.binaryOp .add (.move ⟨6, []⟩) (.move ⟨8, []⟩)))) = _
  rw [hE]
  rfl

/-- Statement 17: `_11 = copy _3`. -/
private theorem st17 (a b c : BitVec 128) (hc : truncateBits .i32 c = c) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 17 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil]) =
      .step (mkState 0 18 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c]) := by
  have hW := write_int .i32 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil]
    11 c hc none
    [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c] rfl rfl
  change (match writePlace _ entryMemory 11 (.int .i32 true) (.scalar ⟨.i32, true, c⟩) with
    | .error k => StepResult.fault k
    | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 18, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
  rw [hW]
  rfl

/-- Statement 18: `_10 = cast(move _11) as i64`. -/
private theorem st18 (a b c z : BitVec 128)
    (hZ : evalIntToIntCast (.scalar ⟨.i32, true, c⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, z⟩))
    (hZt : truncateBits .i64 z = z) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 18 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c]) =
      .step (mkState 0 19 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sNil]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c] entryMemory
      (.int .i64 true) (.cast .intToInt (.move ⟨11, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, z⟩,
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, c⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil], entryMemory)) = _
    rw [hZ]
  have hW := write_int .i64 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil]
    10 z hZt none
    [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sNil] rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 18, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c] } entryMemory ⟨[]⟩
    ⟨10, []⟩ (.cast .intToInt (.move ⟨11, []⟩) (.int .i64 true)) (.int .i64 true) (.scalar ⟨.i64, true, z⟩) [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil] [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sNil] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 18, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sI32 c] } entryMemory ⟨[]⟩
    (.assign ⟨10, []⟩ (.cast .intToInt (.move ⟨11, []⟩) (.int .i64 true)))) = _
  rw [hE]
  rfl

/-- Statement 20: `_4 = Add(move _5, move _10)` on `i64`, with the decoded total. -/
private theorem st20 (a b c z : BitVec 128)
    (hPd : decodeScalar ⟨.i64, true, wAB a b⟩ = decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩)
    (hZd : decodeScalar ⟨.i64, true, z⟩ = decodeScalar ⟨.i32, true, c⟩) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 20 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead]) =
      .step (mkState 0 21 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sNil, sDead]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead] entryMemory
      (.int .i64 true) (.binaryOp .add (.move ⟨5, []⟩) (.move ⟨10, []⟩)) =
      .ok (.scalar ⟨.i64, true, wABC a b c⟩,
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sNil, sDead], entryMemory) := by
    have hL : evalPrimitiveOperand Captured.body_0.locals
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead] entryMemory
        (.move ⟨5, []⟩) = .ok (.scalar ⟨.i64, true, wAB a b⟩,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sI64 z, sDead], entryMemory) := rfl
    have hR2 : evalPrimitiveOperand Captured.body_0.locals
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sI64 z, sDead] entryMemory
        (.move ⟨10, []⟩) = .ok (.scalar ⟨.i64, true, z⟩,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sNil, sDead], entryMemory) := rfl
    unfold evalRvalue
    dsimp only
    rw [hL]
    dsimp only
    rw [hR2]
    dsimp only
    rw [evalBinOp_add_eq .i64 true (wAB a b) z, hPd, hZd]
  have hW := write_int .i64 true [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sNil, sDead]
    4 (wABC a b c) (truncateBits_idem .i64 (bvOfInt 128 (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩))) none
    [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sNil, sDead] rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 20, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead] } entryMemory ⟨[]⟩
    ⟨4, []⟩ (.binaryOp .add (.move ⟨5, []⟩) (.move ⟨10, []⟩)) (.int .i64 true) (.scalar ⟨.i64, true, wABC a b c⟩) [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sNil, sDead] [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sNil, sDead] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 20, locals := [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead] } entryMemory ⟨[]⟩
    (.assign ⟨4, []⟩ (.binaryOp .add (.move ⟨5, []⟩) (.move ⟨10, []⟩)))) = _
  rw [hE]
  rfl

/-- Statement 23: `_0 = Le(move _4, const 2147483647)`. -/
private theorem st23 (a b c : BitVec 128)
    (hQd : decodeScalar ⟨.i64, true, wABC a b c⟩ =
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩)
    (hCd : decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩ = 2147483647) :
    evalStep (bodyProg Captured.body_0) 0
      (mkState 0 23 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sDead, sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 24 [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead,
        sDead, sDead, sDead, sDead]) := by
  have hR : evalRvalue Captured.body_0.locals
      [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sDead, sDead, sDead, sDead, sDead, sDead, sDead] entryMemory
      .bool
      (.binaryOp .le (.move ⟨4, []⟩)
        (.constant (ConstOperand.mk (.int .i64 true) (ConstLit.scalar (BitVec.ofNat 128 2147483647))))) =
      .ok (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)),
        [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead], entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .le (.scalar ⟨.i64, true, wABC a b c⟩)
        (.scalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res,
          [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead], entryMemory)) = _
    rw [(evalBinOp_cmp_eq .i64 true _ _).2.2.2.1, hQd, hCd]
  have hW := write_bool [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead] 0
    (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
      decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))
    [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
      decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead,
      sDead, sDead, sDead, sDead] none rfl rfl
  have hE := evalStatement_assign_ok Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 23, locals := [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sDead, sDead, sDead, sDead, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    ⟨0, []⟩ (.binaryOp .le (.move ⟨4, []⟩) (.constant (ConstOperand.mk (.int .i64 true) (ConstLit.scalar (BitVec.ofNat 128 2147483647))))) .bool (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))) [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead] [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead] entryMemory entryMemory rfl rfl hR hW
  change attachCallers [] (evalStatement Captured.body_0 { defId := 0, blockIdx := 0, stmtIdx := 23, locals := [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sDead, sDead, sDead, sDead, sDead, sDead, sDead] } entryMemory ⟨[]⟩
    (.assign ⟨0, []⟩ (.binaryOp .le (.move ⟨4, []⟩) (.constant (ConstOperand.mk (.int .i64 true) (ConstLit.scalar (BitVec.ofNat 128 2147483647))))))) = _
  rw [hE]
  rfl

/-! ## Symbolic execution of the captured body -/

/-- The body, given the widened operands x, y, z of a, b, c, returns
`decide (a + b + c <= 2147483647)` in the decoded sense. The statement steps are
separate declarations; the rest are `rfl` steps on closed slot lists. -/
private theorem executes_core (a b c x y z : BitVec 128)
    (ha : truncateBits .i32 a = a) (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c)
    (hX : evalIntToIntCast (.scalar ⟨.i32, true, a⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, x⟩))
    (hXt : truncateBits .i64 x = x) (hXd : decodeScalar ⟨.i64, true, x⟩ = decodeScalar ⟨.i32, true, a⟩)
    (hY : evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, y⟩))
    (hYt : truncateBits .i64 y = y) (hYd : decodeScalar ⟨.i64, true, y⟩ = decodeScalar ⟨.i32, true, b⟩)
    (hZ : evalIntToIntCast (.scalar ⟨.i32, true, c⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, z⟩))
    (hZt : truncateBits .i64 z = z) (hZd : decodeScalar ⟨.i64, true, z⟩ = decodeScalar ⟨.i32, true, c⟩) :
    Executes Captured.body_0
      (mkState 0 0 (initLocalsLoop Captured.body_0
        [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
        0 Captured.body_0.locals))
      (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))) := by
  have hPd := dec_wrap2 a b ha hb
  have hQd := dec_wrap3 a b c ha hb hc
  have hInit : initLocalsLoop Captured.body_0
      [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
      0 Captured.body_0.locals =
      [sNil, sI32 a, sI32 b, sI32 c, sDead, sDead, sDead, sDead, sDead, sDead, sDead, sDead] := rfl
  rw [hInit]
  have S0 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 0 [sNil, sI32 a, sI32 b, sI32 c, sDead, sDead, sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 1 [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S1 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 1 [sNil, sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 2 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S2 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 2 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 3 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S3 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 3 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 4 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sNil, sNil, sDead, sDead, sDead, sDead]) := rfl
  have S4 := st4 a b c ha
  have S5 := st5 a b c x hX hXt
  have S6 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 6 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sNil, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 7 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S7 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 7 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 8 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sDead, sDead, sDead]) := rfl
  have S8 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 8 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sDead, sDead, sDead]) =
      .step (mkState 0 9 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sNil, sNil, sDead, sDead]) := rfl
  have S9 := st9 a b c x hb
  have S10 := st10 a b c x y hY hYt
  have S11 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 11 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sNil, sDead, sDead]) =
      .step (mkState 0 12 [sNil, sI32 a, sI32 b, sI32 c, sNil, sNil, sI64 x, sDead, sI64 y, sDead, sDead, sDead]) := rfl
  have S12 := st12 a b c x y hXd hYd
  have S13 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 13 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sNil, sDead, sDead, sDead]) =
      .step (mkState 0 14 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S14 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 14 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sNil, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 15 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S15 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 15 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 16 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sDead]) := rfl
  have S16 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 16 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sDead]) =
      .step (mkState 0 17 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sNil, sNil]) := rfl
  have S17 := st17 a b c hc
  have S18 := st18 a b c z hZ hZt
  have S19 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 19 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sNil]) =
      .step (mkState 0 20 [sNil, sI32 a, sI32 b, sI32 c, sNil, sI64 (wAB a b), sDead, sDead, sDead, sDead, sI64 z, sDead]) := rfl
  have S20 := st20 a b c z hPd hZd
  have S21 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 21 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sNil, sDead]) =
      .step (mkState 0 22 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S22 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 22 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sNil, sDead, sDead, sDead, sDead, sDead, sDead]) =
      .step (mkState 0 23 [sNil, sI32 a, sI32 b, sI32 c, sI64 (wABC a b c), sDead, sDead, sDead, sDead, sDead, sDead, sDead]) := rfl
  have S23 := st23 a b c hQd (const_dec)
  have S24 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 24 [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
          decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sNil, sDead, sDead, sDead,
        sDead, sDead, sDead, sDead]) =
      .step (mkState 0 25 [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
          decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sDead, sDead, sDead, sDead,
        sDead, sDead, sDead, sDead]) := rfl
  have SRet : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 25 [sBool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
          decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), sI32 a, sI32 b, sI32 c, sDead, sDead, sDead, sDead,
        sDead, sDead, sDead, sDead]) =
      .done (.returned ⟨.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), ⟨[]⟩⟩) := rfl
  exact .next S0 (.next S1 (.next S2 (.next S3 (.next S4 (.next S5 (.next S6 (.next S7
    (.next S8 (.next S9 (.next S10 (.next S11 (.next S12 (.next S13 (.next S14 (.next S15
    (.next S16 (.next S17 (.next S18 (.next S19 (.next S20 (.next S21 (.next S22 (.next S23
    (.next S24 (.ret SRet)))))))))))))))))))))))))

/-- The wrapper: destructure the widened operands and apply the core certificate. -/
private theorem executes_stock (a b c : BitVec 128)
    (ha : truncateBits .i32 a = a) (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c) :
    Executes Captured.body_0
      (mkState 0 0 (initLocalsLoop Captured.body_0
        [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
        0 Captured.body_0.locals))
      (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))) := by
  let ⟨x, hX, hXd, hXt⟩ := cast_i32_i64 a (lt32 ha)
  let ⟨y, hY, hYd, hYt⟩ := cast_i32_i64 b (lt32 hb)
  let ⟨z, hZ, hZd, hZt⟩ := cast_i32_i64 c (lt32 hc)
  exact executes_core a b c x y z ha hb hc hX hXt hXd hY hYt hYd hZ hZt hZd

/-! ## Expected claim -/

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩
  · intro defId body found
    cases defId with
    | zero =>
      injection found with hEq
      subst hEq
      refine bodyVerified_of_safe rfl rfl (fun args valid _ => ?_)
      unfold ValidEntryArgs at valid
      change checkArgsMatch args [.int .i32 true, .int .i32 true, .int .i32 true] = true at valid
      rw [checkArgsMatch_cons_iff] at valid
      let ⟨v₁, rest₁, hCons₁, hv₁, hRest₁⟩ := valid
      rw [checkArgsMatch_cons_iff] at hRest₁
      let ⟨v₂, rest₂, hCons₂, hv₂, hRest₂⟩ := hRest₁
      rw [checkArgsMatch_cons_iff] at hRest₂
      let ⟨v₃, rest₃, hCons₃, hv₃, hNil⟩ := hRest₂
      rw [checkArgsMatch_nil_iff] at hNil
      subst hCons₁; subst hCons₂; subst hCons₃; subst hNil
      rw [checkVal_int_iff] at hv₁ hv₂ hv₃
      let ⟨a, hEqA, hA⟩ := hv₁
      let ⟨b, hEqB, hB⟩ := hv₂
      let ⟨c, hEqC, hC⟩ := hv₃
      subst hEqA; subst hEqB; subst hEqC
      exact executes_safe (executes_stock a b c hA hB hC)
    | succ id => cases found
  · refine ⟨Captured.body_0, rfl, fun a b c ha hb hc => ?_⟩
    exact behavior_of_returns rfl rfl (valid_stock_args a b c ha hb hc)
      (executes_returns (executes_stock a b c ha hb hc))

end Proof
