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

/-! ## Symbolic execution of the captured body -/

/-- The body, given the widened operands x, y, z of a, b, c, returns
`decide (a + b + c <= 2147483647)` in the decoded sense. The 25 statements of the single
basic block are stepped one by one. -/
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
  -- Range facts for the decoded operands and the sums.
  have hXb := dec32 a (lt32 ha)
  have hYb := dec32 b (lt32 hb)
  have hZb := dec32 c (lt32 hc)
  have lo1 : Int.negSucc 9223372036854775807 ≤ decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ :=
    int_le_trans (by decide) (int_add_le_add hXb.1 hYb.1)
  have hi1 : decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ ≤ 9223372036854775807 :=
    int_le_trans (int_add_le_add hXb.2 hYb.2) (by decide)
  have lo2 : Int.negSucc 9223372036854775807 ≤
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ :=
    int_le_trans (by decide) (int_add_le_add (int_add_le_add hXb.1 hYb.1) hZb.1)
  have hi2 : decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩
      ≤ 9223372036854775807 :=
    int_le_trans (int_add_le_add (int_add_le_add hXb.2 hYb.2) hZb.2) (by decide)
  have hPd := decode_i64_wrap (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩) lo1 hi1
  have hQd := decode_i64_wrap (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
    decodeScalar ⟨.i32, true, c⟩) lo2 hi2
  -- The constant 2147483647 as an i64 slot value.
  have hCt : truncateBits .i64 (BitVec.ofNat 128 2147483647) = BitVec.ofNat 128 2147483647 :=
    truncateBits_of_toNat_lt (by decide)
  have hCd : decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩ = 2147483647 := by
    rw [hCt, decodeScalar_signed_of_lt_half
      (show (BitVec.ofNat 128 2147483647).toNat < intWidthHalfModulus .i64 by decide)]
    decide
  -- Slot values (MIR locals) used in the trace.
  let nn : LocalSlot := .immediate none
  let dd : LocalSlot := .dead
  let sa : LocalSlot := .immediate (some (.scalar ⟨.i32, true, a⟩))
  let sb : LocalSlot := .immediate (some (.scalar ⟨.i32, true, b⟩))
  let sc : LocalSlot := .immediate (some (.scalar ⟨.i32, true, c⟩))
  let sx : LocalSlot := .immediate (some (.scalar ⟨.i64, true, x⟩))
  let sy : LocalSlot := .immediate (some (.scalar ⟨.i64, true, y⟩))
  let sz : LocalSlot := .immediate (some (.scalar ⟨.i64, true, z⟩))
  have hInit : initLocalsLoop Captured.body_0
      [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
      0 Captured.body_0.locals = [nn, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd] := rfl
  rw [hInit]
  -- Statement 0..3: storageLive 4, 5, 6, 7 (no value change).
  have S0 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 0 [nn, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 1 [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]) := rfl
  have S1 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 1 [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 2 [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, dd, dd]) := rfl
  have S2 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 2 [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 3 [nn, sa, sb, sc, nn, nn, nn, dd, dd, dd, dd, dd]) := rfl
  have S3 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 3 [nn, sa, sb, sc, nn, nn, nn, dd, dd, dd, dd, dd]) =
      .step (mkState 0 4 [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd]) := rfl
  -- Statement 4: _7 = copy _1.
  have S4 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 4 [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd]) =
      .step (mkState 0 5 [nn, sa, sb, sc, nn, nn, nn, sa, dd, dd, dd, dd]) := by
    have hW := write_int .i32 true [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd] 7 a ha none
      [nn, sa, sb, sc, nn, nn, nn, sa, dd, dd, dd, dd] rfl rfl
    change (match writePlace _ entryMemory 7 (.int .i32 true) (.scalar ⟨.i32, true, a⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 5, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]
    rfl
  -- Statement 5: _6 = cast(move _7) as i64.
  have R5 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, nn, nn, nn, sa, dd, dd, dd, dd] entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨7, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, x⟩, [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, a⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd], entryMemory)) = _
    rw [hX]
  have S5 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 5 [nn, sa, sb, sc, nn, nn, nn, sa, dd, dd, dd, dd]) =
      .step (mkState 0 6 [nn, sa, sb, sc, nn, nn, sx, nn, dd, dd, dd, dd]) := by
    have hW := write_int .i64 true [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd] 6 x hXt none
      [nn, sa, sb, sc, nn, nn, sx, nn, dd, dd, dd, dd] rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R5]
    dsimp only
    rw [hW]
  -- Statements 6..8: storageDead 7, storageLive 8, storageLive 9.
  have S6 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 6 [nn, sa, sb, sc, nn, nn, sx, nn, dd, dd, dd, dd]) =
      .step (mkState 0 7 [nn, sa, sb, sc, nn, nn, sx, dd, dd, dd, dd, dd]) := rfl
  have S7 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 7 [nn, sa, sb, sc, nn, nn, sx, dd, dd, dd, dd, dd]) =
      .step (mkState 0 8 [nn, sa, sb, sc, nn, nn, sx, dd, nn, dd, dd, dd]) := rfl
  have S8 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 8 [nn, sa, sb, sc, nn, nn, sx, dd, nn, dd, dd, dd]) =
      .step (mkState 0 9 [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd]) := rfl
  -- Statement 9: _9 = copy _2.
  have S9 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 9 [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd]) =
      .step (mkState 0 10 [nn, sa, sb, sc, nn, nn, sx, dd, nn, sb, dd, dd]) := by
    have hW := write_int .i32 true [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd] 9 b hb none
      [nn, sa, sb, sc, nn, nn, sx, dd, nn, sb, dd, dd] rfl rfl
    change (match writePlace _ entryMemory 9 (.int .i32 true) (.scalar ⟨.i32, true, b⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 10, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]
    rfl
  -- Statement 10: _8 = cast(move _9) as i64.
  have R10 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, nn, nn, sx, dd, nn, sb, dd, dd] entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨9, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, y⟩, [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd], entryMemory)) = _
    rw [hY]
  have S10 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 10 [nn, sa, sb, sc, nn, nn, sx, dd, nn, sb, dd, dd]) =
      .step (mkState 0 11 [nn, sa, sb, sc, nn, nn, sx, dd, sy, nn, dd, dd]) := by
    have hW := write_int .i64 true [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd] 8 y hYt none
      [nn, sa, sb, sc, nn, nn, sx, dd, sy, nn, dd, dd] rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R10]
    dsimp only
    rw [hW]
  -- Statement 11: storageDead 9.
  have S11 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 11 [nn, sa, sb, sc, nn, nn, sx, dd, sy, nn, dd, dd]) =
      .step (mkState 0 12 [nn, sa, sb, sc, nn, nn, sx, dd, sy, dd, dd, dd]) := rfl
  -- Statement 12: _5 = Add(move _6, move _8), with the decoded sum PE.
  have R12 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, nn, nn, sx, dd, sy, dd, dd, dd] entryMemory (.int .i64 true)
      (.binaryOp .add (.move ⟨6, []⟩) (.move ⟨8, []⟩)) =
      .ok (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
          (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))⟩,
        [nn, sa, sb, sc, nn, nn, nn, dd, nn, dd, dd, dd], entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .add (.scalar ⟨.i64, true, x⟩) (.scalar ⟨.i64, true, y⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, nn, nn, dd, nn, dd, dd, dd], entryMemory)) = _
    rw [evalBinOp_add_eq .i64 true x y, hXd, hYd]
  have S12 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 12 [nn, sa, sb, sc, nn, nn, sx, dd, sy, dd, dd, dd]) =
      .step (mkState 0 13 [nn, sa, sb, sc, nn,
        .immediate (some (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
          (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))⟩)),
        nn, dd, nn, dd, dd, dd]) := by
    have hW := write_int .i64 true [nn, sa, sb, sc, nn, nn, nn, dd, nn, dd, dd, dd] 5
      (truncateBits .i64 (bvOfInt 128 (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩)))
      (truncateBits_idem .i64 _) none
      [nn, sa, sb, sc, nn,
        .immediate (some (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
          (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))⟩)),
        nn, dd, nn, dd, dd, dd] rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R12]
    dsimp only
    rw [hW]
  -- Shared slot values after the decoded sums.
  let sP : LocalSlot := .immediate (some (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
    (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))⟩))
  let sQ : LocalSlot := .immediate (some (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
    (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩))⟩))
  let sr : LocalSlot := .immediate (some (.bool (decide (decodeScalar ⟨.i32, true, a⟩ +
    decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))))
  -- Statements 13..16: storageDead 8, storageDead 6, storageLive 10, storageLive 11.
  have S13 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 13 [nn, sa, sb, sc, nn, sP, nn, dd, nn, dd, dd, dd]) =
      .step (mkState 0 14 [nn, sa, sb, sc, nn, sP, nn, dd, dd, dd, dd, dd]) := rfl
  have S14 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 14 [nn, sa, sb, sc, nn, sP, nn, dd, dd, dd, dd, dd]) =
      .step (mkState 0 15 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, dd, dd]) := rfl
  have S15 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 15 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 16 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, dd]) := rfl
  have S16 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 16 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, dd]) =
      .step (mkState 0 17 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn]) := rfl
  -- Statement 17: _11 = copy _3.
  have S17 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 17 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn]) =
      .step (mkState 0 18 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, sc]) := by
    have hW := write_int .i32 true [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn] 11 c hc none
      [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, sc] rfl rfl
    change (match writePlace _ entryMemory 11 (.int .i32 true) (.scalar ⟨.i32, true, c⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 18, locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]
    rfl
  -- Statement 18: _10 = cast(move _11) as i64.
  have R18 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, sc] entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨11, []⟩) (.int .i64 true)) =
      .ok (.scalar ⟨.i64, true, z⟩, [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn], entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, c⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn], entryMemory)) = _
    rw [hZ]
  have S18 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 18 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, sc]) =
      .step (mkState 0 19 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, nn]) := by
    have hW := write_int .i64 true [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, nn, nn] 10 z hZt none
      [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, nn] rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R18]
    dsimp only
    rw [hW]
  -- Statement 19: storageDead 11.
  have S19 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 19 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, nn]) =
      .step (mkState 0 20 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, dd]) := rfl
  -- Statement 20: _4 = Add(move _5, move _10), with the decoded total.
  have R20 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, dd] entryMemory (.int .i64 true)
      (.binaryOp .add (.move ⟨5, []⟩) (.move ⟨10, []⟩)) =
      .ok (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
          (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩))⟩,
        [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, nn, dd], entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .add (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
        (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩))⟩) (.scalar ⟨.i64, true, z⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, nn, dd], entryMemory)) = _
    rw [evalBinOp_add_eq .i64 true _ z, hPd, hZd]
  have S20 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 20 [nn, sa, sb, sc, nn, sP, dd, dd, dd, dd, sz, dd]) =
      .step (mkState 0 21 [nn, sa, sb, sc, sQ, nn, dd, dd, dd, dd, nn, dd]) := by
    have hW := write_int .i64 true [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, nn, dd] 4
      (truncateBits .i64 (bvOfInt 128
        (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩)))
      (truncateBits_idem .i64 _) none
      [nn, sa, sb, sc, sQ, nn, dd, dd, dd, dd, nn, dd] rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R20]
    dsimp only
    rw [hW]
  -- Statements 21, 22: storageDead 10, storageDead 5.
  have S21 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 21 [nn, sa, sb, sc, sQ, nn, dd, dd, dd, dd, nn, dd]) =
      .step (mkState 0 22 [nn, sa, sb, sc, sQ, nn, dd, dd, dd, dd, dd, dd]) := rfl
  have S22 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 22 [nn, sa, sb, sc, sQ, nn, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 23 [nn, sa, sb, sc, sQ, dd, dd, dd, dd, dd, dd, dd]) := rfl
  -- Statement 23: _0 = Le(move _4, const 2147483647).
  have R23 : evalRvalue
      [.bool, .int .i32 true, .int .i32 true, .int .i32 true, .int .i64 true, .int .i64 true,
       .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true, .int .i64 true, .int .i32 true]
      [nn, sa, sb, sc, sQ, dd, dd, dd, dd, dd, dd, dd] entryMemory .bool
      (.binaryOp .le (.move ⟨4, []⟩)
        (.constant (ConstOperand.mk (.int .i64 true) (ConstLit.scalar (BitVec.ofNat 128 2147483647))))) =
      .ok (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)),
        [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd], entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .le (.scalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128
        (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩))⟩)
        (.scalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd], entryMemory)) = _
    rw [(evalBinOp_cmp_eq .i64 true _ _).2.2.2.1, hQd, hCd]
  have S23 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 23 [nn, sa, sb, sc, sQ, dd, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 24 [sr, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]) := by
    have hW := write_bool [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd] 0 (decide
        (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
          decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))
      [sr, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd] none rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R23]
    dsimp only
    rw [hW]
  -- Statement 24: storageDead 4, then the return terminator.
  have S24 : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 24 [sr, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]) =
      .step (mkState 0 25 [sr, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd]) := rfl
  have SRet : evalStep (bodyProg Captured.body_0) 0
      (mkState 0 25 [sr, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd]) =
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
