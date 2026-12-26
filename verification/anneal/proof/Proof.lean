-- Proof of `stock_addition_fits` (verification/anneal/src/lib.rs) against the captured
-- MIR in `Captured.program` and the specification in `Spec.specs`.
--
-- Structure:
-- * `BodyVerified`: the body is executed symbolically on arbitrary `i32` arguments via an
--   `Executes` certificate, which gives `Safe` (no undefined or unsupported fault).
-- * `Behavior`: the same certificate gives `Returns`, and `behavior_of_returns` lifts it
--   to `Behavior` on `entryProgForBody`.
-- The 25 statements of the single basic block are stepped one by one, following the
-- pattern of the `multi_u32_add` corpus example.
--
-- Unverified: this file was written without a local Lean toolchain. It is checked only by
-- the Anneal CI job. The lemma names were checked against the anneal source
-- (`theory/Anneal/MirWp/*`, `trusted/lean/Trusted/*`).
module
prelude
public import Expected
import Anneal.MirWp

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

/-! ## Numeric facts about the integer moduli -/

private theorem mod_i32 : intWidthModulus .i32 = 4294967296 := rfl
private theorem half_i32 : intWidthHalfModulus .i32 = 2147483648 := rfl
private theorem mod_i64 : intWidthModulus .i64 = 18446744073709551616 := rfl
private theorem half_i64 : intWidthHalfModulus .i64 = 9223372036854775808 := rfl

private theorem toNat_ofNat_i64 (n : Nat) (h : n < 18446744073709551616) :
    (BitVec.ofNat 128 n).toNat = n := by
  rw [BitVec.toNat_ofNat]
  exact Nat.mod_eq_of_lt (Nat.lt_of_lt_of_le h (by decide))

/-- A bit pattern that is fixed by `truncateBits w` lies below the modulus of `w`. -/
private theorem toNat_lt_of_trunc {w : IntWidth} {b : BitVec 128}
    (h : truncateBits w b = b) : b.toNat < intWidthModulus w := by
  have h1 := toNat_truncateBits w b
  rw [h] at h1
  calc b.toNat = b.toNat % intWidthModulus w := h1
    _ < intWidthModulus w := Nat.mod_lt _ (intWidth_modulus_pos w)

/-! ## Decoded value bounds and wrap-around -/

/-- Decoded `i32` values lie in `[-2^31, 2^31)`. -/
private theorem decode_i32_bounds (b : BitVec 128) (hb : b.toNat < intWidthModulus .i32) :
    -2147483648 ≤ decodeScalar ⟨.i32, true, b⟩ ∧ decodeScalar ⟨.i32, true, b⟩ < 2147483648 := by
  have hb' : b.toNat < 4294967296 := by rw [← mod_i32]; exact hb
  cases Nat.lt_or_ge b.toNat (intWidthHalfModulus .i32) with
  | inl h =>
    have hn : b.toNat < 2147483648 := by rw [← half_i32]; exact h
    rw [decodeScalar_signed_of_lt_half h, Int.ofNat_eq_coe]
    constructor <;> omega
  | inr h =>
    have hn : 2147483648 ≤ b.toNat := by rw [← half_i32]; exact h
    rw [decodeScalar_signed_of_ge_half h hb, Int.negSucc_eq, mod_i32]
    constructor <;> omega

/-- Writing an integer that fits in `i64` into a `i64` slot decodes back to the integer. -/
private theorem decode_i64_wrap (z : Int)
    (hlo : -9223372036854775808 ≤ z) (hhi : z < 9223372036854775808) :
    decodeScalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128 z)⟩ = z := by
  cases z with
  | ofNat n =>
    have hn : n < 9223372036854775808 := by omega
    have hlt : n < intWidthModulus .i64 := by rw [mod_i64]; omega
    have hv : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat = n := by
      rw [truncateBits_bvOfInt_ofNat_toNat]
      exact Nat.mod_eq_of_lt hlt
    have hh : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat < intWidthHalfModulus .i64 := by
      rw [hv, half_i64]; exact hn
    rw [decodeScalar_signed_of_lt_half hh, hv]
  | negSucc m =>
    rw [Int.negSucc_eq] at hlo
    have hm : m < 9223372036854775808 := by omega
    have hmm : Nat.mod m (intWidthModulus .i64) = m := by
      rw [mod_i64]; exact Nat.mod_eq_of_lt (by omega)
    have hv : (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat
        = intWidthModulus .i64 - (m + 1) := by
      rw [truncateBits_bvOfInt_negSucc_toNat, hmm]
    have hLt : (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat < intWidthModulus .i64 := by
      rw [hv, mod_i64]; omega
    have hGe : intWidthHalfModulus .i64 ≤ (truncateBits .i64 (bvOfInt 128 (Int.negSucc m))).toNat := by
      rw [hv, mod_i64, half_i64]; omega
    rw [decodeScalar_signed_of_ge_half hGe hLt, hv, mod_i64]
    congr 1
    omega

/-! ## Sign extension `i32 as i64` -/

/-- `i32 as i64` on a signed scalar keeps its decoded value and is fixed by `truncateBits .i64`. -/
private theorem cast_i32_i64 (b : BitVec 128) (hb : b.toNat < intWidthModulus .i32) :
    ∃ y : BitVec 128,
      evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) = .ok (.scalar ⟨.i64, true, y⟩) ∧
      truncateBits .i64 y = y ∧
      decodeScalar ⟨.i64, true, y⟩ = decodeScalar ⟨.i32, true, b⟩ := by
  have hb' : b.toNat < 4294967296 := by rw [← mod_i32]; exact hb
  cases Nat.lt_or_ge b.toNat (intWidthHalfModulus .i32) with
  | inl hnn =>
    have hn : b.toNat < 2147483648 := by rw [← half_i32]; exact hnn
    have h64 : b.toNat < intWidthModulus .i64 := by rw [mod_i64]; omega
    have h64h : b.toNat < intWidthHalfModulus .i64 := by rw [half_i64]; omega
    refine ⟨truncateBits .i64 b, evalIntToIntCast_signed_of_nonneg .i32 .i64 true hnn,
      truncateBits_idem .i64 b, ?_⟩
    rw [truncateBits_of_toNat_lt h64, decodeScalar_signed_of_lt_half h64h,
      decodeScalar_signed_of_lt_half hnn]
  | inr hneg =>
    have hg : 2147483648 ≤ b.toNat := by rw [← half_i32]; exact hneg
    have hmod : Nat.mod (4294967296 - b.toNat - 1) 18446744073709551616
        = 4294967296 - b.toNat - 1 :=
      Nat.mod_eq_of_lt (by omega)
    have e : 4294967296 - b.toNat - 1 + 1 = 4294967296 - b.toNat := by omega
    have hev : evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true)
        = .ok (.scalar ⟨.i64, true,
            BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))⟩) := by
      rw [evalIntToIntCast_signed_of_neg .i32 .i64 true hneg hb, mod_i32, mod_i64, hmod, e]
    have hyN : (BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))).toNat
        = 18446744073709551616 - (4294967296 - b.toNat) :=
      toNat_ofNat_i64 _ (by omega)
    refine ⟨BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat)), hev, ?_, ?_⟩
    · exact truncateBits_of_toNat_lt (by rw [hyN, mod_i64]; omega)
    · rw [decodeScalar_signed_of_ge_half
          (by rw [hyN, half_i64]; omega : intWidthHalfModulus .i64 ≤
            (BitVec.ofNat 128 (18446744073709551616 - (4294967296 - b.toNat))).toNat)
          (by rw [hyN, mod_i64]; omega : (BitVec.ofNat 128
            (18446744073709551616 - (4294967296 - b.toNat))).toNat < intWidthModulus .i64),
        hyN, decodeScalar_signed_of_ge_half hneg hb, mod_i64, mod_i32]
      congr 1
      omega

/-! ## Scalar write and boolean write helpers -/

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

/-! ## Argument inversion -/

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

private theorem valid_stock_inv (args : List Val) (h : ValidEntryArgs Captured.body_0 args) :
    ∃ a b c : BitVec 128, args = [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩,
        .scalar ⟨.i32, true, c⟩] ∧
      truncateBits .i32 a = a ∧ truncateBits .i32 b = b ∧ truncateBits .i32 c = c := by
  unfold ValidEntryArgs at h
  change checkArgsMatch args [.int .i32 true, .int .i32 true, .int .i32 true] = true at h
  rw [checkArgsMatch_cons_iff] at h
  obtain ⟨v1, r1, rfl, hv1, h1⟩ := h
  rw [checkArgsMatch_cons_iff] at h1
  obtain ⟨v2, r2, rfl, hv2, h2⟩ := h1
  rw [checkArgsMatch_cons_iff] at h2
  obtain ⟨v3, r3, rfl, hv3, h3⟩ := h2
  rw [checkArgsMatch_nil_iff] at h3
  subst h3
  rw [checkVal_int_iff] at hv1 hv2 hv3
  obtain ⟨a, rfl, ha⟩ := hv1
  obtain ⟨b, rfl, hb⟩ := hv2
  obtain ⟨c, rfl, hc⟩ := hv3
  exact ⟨a, b, c, rfl, ha, hb, hc⟩

/-! ## Symbolic execution certificate for the body -/

/-- The captured body, run on arbitrary `i32` arguments, returns
`stock + held + quantity <= 2147483647` as a `bool`. The 25 statements of the single
basic block are stepped one by one. -/
private theorem executes_stock (a b c : BitVec 128)
    (ha : truncateBits .i32 a = a) (hb : truncateBits .i32 b = b) (hc : truncateBits .i32 c = c) :
    Executes Captured.body_0
      (mkState 0 0 (initLocalsLoop Captured.body_0
        [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
        0 Captured.body_0.locals))
      (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))) := by
  -- Widened operands.
  obtain ⟨x, hX, hXt, hXd⟩ := cast_i32_i64 a (toNat_lt_of_trunc ha)
  obtain ⟨y, hY, hYt, hYd⟩ := cast_i32_i64 b (toNat_lt_of_trunc hb)
  obtain ⟨z, hZ, hZt, hZd⟩ := cast_i32_i64 c (toNat_lt_of_trunc hc)
  have bx := decode_i32_bounds a (toNat_lt_of_trunc ha)
  have bY := decode_i32_bounds b (toNat_lt_of_trunc hb)
  have bz := decode_i32_bounds c (toNat_lt_of_trunc hc)
  rw [← hXd] at bx
  rw [← hYd] at bY
  rw [← hZd] at bz
  -- Intermediate sums, kept as opaque bit patterns with defining equations.
  obtain ⟨S1, hS1def⟩ : ∃ s : BitVec 128,
      s = truncateBits .i64 (bvOfInt 128 (decodeScalar ⟨.i64, true, x⟩ + decodeScalar ⟨.i64, true, y⟩)) :=
    ⟨_, rfl⟩
  obtain ⟨S2, hS2def⟩ : ∃ s : BitVec 128,
      s = truncateBits .i64 (bvOfInt 128 (decodeScalar ⟨.i64, true, S1⟩ + decodeScalar ⟨.i64, true, z⟩)) :=
    ⟨_, rfl⟩
  have hS1t : truncateBits .i64 S1 = S1 := by
    rw [hS1def]; exact truncateBits_idem .i64 _
  have hS2t : truncateBits .i64 S2 = S2 := by
    rw [hS2def]; exact truncateBits_idem .i64 _
  have hS1v : decodeScalar ⟨.i64, true, S1⟩ = decodeScalar ⟨.i64, true, x⟩ + decodeScalar ⟨.i64, true, y⟩ := by
    rw [hS1def]; exact decode_i64_wrap _ (by omega) (by omega)
  have hS2v : decodeScalar ⟨.i64, true, S2⟩ = decodeScalar ⟨.i64, true, S1⟩ + decodeScalar ⟨.i64, true, z⟩ := by
    rw [hS2def]; exact decode_i64_wrap _ (by omega) (by omega)
  -- The constant 2147483647 as an i64.
  have hCn : (BitVec.ofNat 128 2147483647).toNat = 2147483647 :=
    toNat_ofNat_i64 2147483647 (by decide)
  have hCt : truncateBits .i64 (BitVec.ofNat 128 2147483647) = BitVec.ofNat 128 2147483647 :=
    truncateBits_of_toNat_lt (by rw [hCn, mod_i64]; decide)
  have hCh : (BitVec.ofNat 128 2147483647).toNat < intWidthHalfModulus .i64 := by
    rw [hCn, half_i64]; decide
  have hCd : decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩ = 2147483647 := by
    rw [hCt, decodeScalar_signed_of_lt_half hCh]
    simp [hCn]
  -- The comparison, after rewriting every decoded value to its i32 source.
  have hPQ : decodeScalar ⟨.i64, true, S2⟩ ≤
      decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩ ↔
      decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647 := by
    rw [hCd, hS2v, hS1v, hXd, hYd, hZd]
  have hbv : decide (decodeScalar ⟨.i64, true, S2⟩ ≤
      decodeScalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩) =
      decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647) :=
    decide_eq_decide.mpr hPQ
  -- Local slot contents at each program point (slot 0 is the return place).
  let nn : LocalSlot := .immediate none
  let dd : LocalSlot := .dead
  let sa : LocalSlot := .immediate (some (.scalar ⟨.i32, true, a⟩))
  let sb : LocalSlot := .immediate (some (.scalar ⟨.i32, true, b⟩))
  let sc : LocalSlot := .immediate (some (.scalar ⟨.i32, true, c⟩))
  let sx : LocalSlot := .immediate (some (.scalar ⟨.i64, true, x⟩))
  let sy : LocalSlot := .immediate (some (.scalar ⟨.i64, true, y⟩))
  let sz : LocalSlot := .immediate (some (.scalar ⟨.i64, true, z⟩))
  let s1 : LocalSlot := .immediate (some (.scalar ⟨.i64, true, S1⟩))
  let s2 : LocalSlot := .immediate (some (.scalar ⟨.i64, true, S2⟩))
  let sr : LocalSlot := .immediate (some (.bool (decide (decodeScalar ⟨.i32, true, a⟩ +
    decodeScalar ⟨.i32, true, b⟩ + decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647))))
  let L0 : List LocalSlot := [nn, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd]
  let L1 : List LocalSlot := [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]
  let L2 : List LocalSlot := [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, dd, dd]
  let L3 : List LocalSlot := [nn, sa, sb, sc, nn, nn, nn, dd, dd, dd, dd, dd]
  let L4 : List LocalSlot := [nn, sa, sb, sc, nn, nn, nn, nn, dd, dd, dd, dd]
  let L5 : List LocalSlot := [nn, sa, sb, sc, nn, nn, nn, sa, dd, dd, dd, dd]
  let L6 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, nn, dd, dd, dd, dd]
  let L7 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, dd, dd, dd, dd]
  let L8 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, nn, dd, dd, dd]
  let L9 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, nn, nn, dd, dd]
  let L10 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, nn, sb, dd, dd]
  let L11 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, sy, nn, dd, dd]
  let L12 : List LocalSlot := [nn, sa, sb, sc, nn, nn, sx, dd, sy, dd, dd, dd]
  let M12 : List LocalSlot := [nn, sa, sb, sc, nn, nn, nn, dd, nn, dd, dd, dd]
  let L13 : List LocalSlot := [nn, sa, sb, sc, nn, s1, nn, dd, nn, dd, dd, dd]
  let L14 : List LocalSlot := [nn, sa, sb, sc, nn, s1, nn, dd, dd, dd, dd, dd]
  let L15 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, dd, dd]
  let L16 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, nn, dd]
  let L17 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, nn, nn]
  let L18 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, nn, sc]
  let L19 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, sz, nn]
  let L20 : List LocalSlot := [nn, sa, sb, sc, nn, s1, dd, dd, dd, dd, sz, dd]
  let M20 : List LocalSlot := [nn, sa, sb, sc, nn, nn, dd, dd, dd, dd, nn, dd]
  let L21 : List LocalSlot := [nn, sa, sb, sc, s2, nn, dd, dd, dd, dd, nn, dd]
  let L22 : List LocalSlot := [nn, sa, sb, sc, s2, nn, dd, dd, dd, dd, dd, dd]
  let L23 : List LocalSlot := [nn, sa, sb, sc, s2, dd, dd, dd, dd, dd, dd, dd]
  let M23 : List LocalSlot := [nn, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]
  let L24 : List LocalSlot := [sr, sa, sb, sc, nn, dd, dd, dd, dd, dd, dd, dd]
  let L25 : List LocalSlot := [sr, sa, sb, sc, dd, dd, dd, dd, dd, dd, dd, dd]
  have hInit : initLocalsLoop Captured.body_0
      [.scalar ⟨.i32, true, a⟩, .scalar ⟨.i32, true, b⟩, .scalar ⟨.i32, true, c⟩]
      0 Captured.body_0.locals = L0 := rfl
  -- statement 0..3: storageLive 4, 5, 6, 7
  have S0 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 0 L0) = .step (mkState 0 1 L1) := rfl
  have S1 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 1 L1) = .step (mkState 0 2 L2) := rfl
  have S2 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 2 L2) = .step (mkState 0 3 L3) := rfl
  have S3 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 3 L3) = .step (mkState 0 4 L4) := rfl
  -- statement 4: _7 = copy _1
  have S4 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 4 L4) = .step (mkState 0 5 L5) := by
    have hW := write_int .i32 true L4 7 a ha none L5 rfl rfl
    change (match writePlace _ entryMemory 7 (.int .i32 true) (.scalar ⟨.i32, true, a⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 5,
          locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]; rfl
  -- statement 5: _6 = cast(move _7) as i64
  have R5 : evalRvalue Captured.body_0.locals L5 entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨7, []⟩) (.int .i64 true)) = .ok (.scalar ⟨.i64, true, x⟩, L4, entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, a⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, L4, entryMemory)) = _
    rw [hX]
  have S5 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 5 L5) = .step (mkState 0 6 L6) := by
    have hW := write_int .i64 true L4 6 x hXt none L6 rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R5]
    dsimp only
    rw [hW]
  -- statement 6, 7: storageDead 7, storageLive 8
  have S6 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 6 L6) = .step (mkState 0 7 L7) := rfl
  have S7 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 7 L7) = .step (mkState 0 8 L8) := rfl
  have S8 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 8 L8) = .step (mkState 0 9 L9) := rfl
  -- statement 9: _9 = copy _2
  have S9 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 9 L9) = .step (mkState 0 10 L10) := by
    have hW := write_int .i32 true L9 9 b hb none L10 rfl rfl
    change (match writePlace _ entryMemory 9 (.int .i32 true) (.scalar ⟨.i32, true, b⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 10,
          locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]; rfl
  -- statement 10: _8 = cast(move _9) as i64
  have R10 : evalRvalue Captured.body_0.locals L10 entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨9, []⟩) (.int .i64 true)) = .ok (.scalar ⟨.i64, true, y⟩, L9, entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, b⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, L9, entryMemory)) = _
    rw [hY]
  have S10 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 10 L10) = .step (mkState 0 11 L11) := by
    have hW := write_int .i64 true L9 8 y hYt none L11 rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R10]
    dsimp only
    rw [hW]
  -- statement 11: storageDead 9
  have S11 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 11 L11) = .step (mkState 0 12 L12) := rfl
  -- statement 12: _5 = Add(move _6, move _8)
  have R12 : evalRvalue Captured.body_0.locals L12 entryMemory (.int .i64 true)
      (.binaryOp .add (.move ⟨6, []⟩) (.move ⟨8, []⟩)) =
      .ok (.scalar ⟨.i64, true, S1⟩, M12, entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .add (.scalar ⟨.i64, true, x⟩) (.scalar ⟨.i64, true, y⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, M12, entryMemory)) = _
    rw [evalBinOp_add_eq .i64 true x y, hS1def]
  have S12 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 12 L12) = .step (mkState 0 13 L13) := by
    have hW := write_int .i64 true M12 5 S1 hS1t none L13 rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R12]
    dsimp only
    rw [hW]
  -- statements 13..16: storageDead 8, storageDead 6, storageLive 10, storageLive 11
  have S13 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 13 L13) = .step (mkState 0 14 L14) := rfl
  have S14 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 14 L14) = .step (mkState 0 15 L15) := rfl
  have S15 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 15 L15) = .step (mkState 0 16 L16) := rfl
  have S16 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 16 L16) = .step (mkState 0 17 L17) := rfl
  -- statement 17: _11 = copy _3
  have S17 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 17 L17) = .step (mkState 0 18 L18) := by
    have hW := write_int .i32 true L17 11 c hc none L18 rfl rfl
    change (match writePlace _ entryMemory 11 (.int .i32 true) (.scalar ⟨.i32, true, c⟩) with
      | .error k => StepResult.fault k
      | .ok (ls, m) => StepResult.step ({ frames := [{ defId := 0, blockIdx := 0, stmtIdx := 18,
          locals := ls }], callerMem := ⟨[]⟩, mem := m } : State)) = _
    rw [hW]; rfl
  -- statement 18: _10 = cast(move _11) as i64
  have R18 : evalRvalue Captured.body_0.locals L18 entryMemory (.int .i64 true)
      (.cast .intToInt (.move ⟨11, []⟩) (.int .i64 true)) = .ok (.scalar ⟨.i64, true, z⟩, L17, entryMemory) := by
    unfold evalRvalue
    change (match evalIntToIntCast (.scalar ⟨.i32, true, c⟩) (.int .i64 true) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, L17, entryMemory)) = _
    rw [hZ]
  have S18 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 18 L18) = .step (mkState 0 19 L19) := by
    have hW := write_int .i64 true L17 10 z hZt none L19 rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R18]
    dsimp only
    rw [hW]
  -- statement 19, 21, 22: storageDead 11, storageDead 10, storageDead 5
  have S19 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 19 L19) = .step (mkState 0 20 L20) := rfl
  -- statement 20: _4 = Add(move _5, move _10)
  have R20 : evalRvalue Captured.body_0.locals L20 entryMemory (.int .i64 true)
      (.binaryOp .add (.move ⟨5, []⟩) (.move ⟨10, []⟩)) =
      .ok (.scalar ⟨.i64, true, S2⟩, M20, entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .add (.scalar ⟨.i64, true, S1⟩) (.scalar ⟨.i64, true, z⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, M20, entryMemory)) = _
    rw [evalBinOp_add_eq .i64 true S1 z, hS2def]
  have S20 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 20 L20) = .step (mkState 0 21 L21) := by
    have hW := write_int .i64 true M20 4 S2 hS2t none L21 rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R20]
    dsimp only
    rw [hW]
  have S21 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 21 L21) = .step (mkState 0 22 L22) := rfl
  have S22 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 22 L22) = .step (mkState 0 23 L23) := rfl
  -- statement 23: _0 = Le(move _4, const 2147483647)
  have R23 : evalRvalue Captured.body_0.locals L23 entryMemory .bool
      (.binaryOp .le (.move ⟨4, []⟩)
        (.constant (ConstOperand.mk (.int .i64 true) (ConstLit.scalar (BitVec.ofNat 128 2147483647))))) =
      .ok (.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), M23, entryMemory) := by
    unfold evalRvalue
    change (match evalBinOp .le (.scalar ⟨.i64, true, S2⟩)
        (.scalar ⟨.i64, true, truncateBits .i64 (BitVec.ofNat 128 2147483647)⟩) with
      | .error k => Except.error k
      | .ok res => Except.ok (res, M23, entryMemory)) = _
    rw [(evalBinOp_cmp_eq .i64 true S2 (truncateBits .i64 (BitVec.ofNat 128 2147483647))).2.2.2.1, hbv]
  have S23 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 23 L23) = .step (mkState 0 24 L24) := by
    have hW := write_bool M23 0 (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)) L24 none rfl rfl
    unfold evalStep bodyProg evalStatement activeFrameBody attachCallers
    dsimp only [Captured.body_0, Trusted.MirSemantics.getElem?, mkState]
    rw [ite_bool_false (rfl : (!([].isEmpty)) = false)]
    rw [R23]
    dsimp only
    rw [hW]
  -- statement 24: storageDead 4, then return
  have S24 : evalStep (bodyProg Captured.body_0) 0 (mkState 0 24 L24) = .step (mkState 0 25 L25) := rfl
  have SRet : evalStep (bodyProg Captured.body_0) 0 (mkState 0 25 L25) =
      .done (.returned ⟨.bool (decide (decodeScalar ⟨.i32, true, a⟩ + decodeScalar ⟨.i32, true, b⟩ +
        decodeScalar ⟨.i32, true, c⟩ ≤ 2147483647)), ⟨[]⟩⟩) := rfl
  rw [hInit]
  exact .next S0 (.next S1 (.next S2 (.next S3 (.next S4 (.next S5 (.next S6 (.next S7
    (.next S8 (.next S9 (.next S10 (.next S11 (.next S12 (.next S13 (.next S14 (.next S15
    (.next S16 (.next S17 (.next S18 (.next S19 (.next S20 (.next S21 (.next S22 (.next S23
    (.next S24 (.ret SRet)))))))))))))))))))))))))

/-! ## Expected claim -/

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩
  · intro defId body found
    cases defId with
    | zero =>
      injection found with hEq
      subst hEq
      refine bodyVerified_of_safe rfl rfl (fun args valid _ => ?_)
      obtain ⟨a, b, c, rfl, ha, hb, hc⟩ := valid_stock_inv args valid
      exact executes_safe (executes_stock a b c ha hb hc)
    | succ id => cases found
  · refine ⟨Captured.body_0, rfl, fun a b c ha hb hc => ?_⟩
    exact behavior_of_returns rfl rfl (valid_stock_args a b c ha hb hc)
      (executes_returns (executes_stock a b c ha hb hc))

end Proof
