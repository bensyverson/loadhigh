//! Review rv159's probes of commit 6cb45fb3 (a recycle pool's replacing
//! spawn on the ROM, and place reads pinned where a record default runs a
//! proc). Each probe asserts what the language requires (the ROM agrees
//! with the interpreter, or the lowering refuses the case by name), so a
//! red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A recycling spawn whose argument's record default runs a proc that
/// spawns into the same full pool. The interpreter reserves the replaced
/// slot before it evaluates the arguments, so the nested spawn replaces
/// the next oldest and the outer spawn still lands; the ROM frees the
/// oldest (Op::Recycle), then the nested spawn takes that free slot, and
/// the outer `Spawn_G` finds none. Refused by name (recycles.rs ▸
/// arguments_spawn) since a proc that spawns is placed in its caller.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_recycle_argument_default_spawns_into_the_same_pool() {
    let src = r#"game RvNest { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  q: Q = Q(b: 0)
}
pool sparks: Spark[2] recycle
proc extra() -> u8 {
  spawn Spark(v: 99) in sparks
  return 1
}
record Q { b: u8 = extra() }
scene S {
  every frame {
    k += 1
    if k < 6 { spawn Spark(v: k, q: Q()) in sparks }
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused(
        "rv159-nest",
        src,
        &ticks(8),
        "a spawn into a `recycle` pool whose arguments run a proc that spawns",
    );
}

/// A kind's own field default constructs a record whose default bumps
/// `n`; the spawn's written argument reads `n`. The interpreter runs the
/// kind's defaults first (start_fields), then the arguments.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_kind_field_default_runs_before_the_written_argument() {
    let src = r#"game RvKindDef { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
actor K 8x8 {
  q: Q = Q()
  a: u8 = 0
}
pool ks: K[2] recycle
scene S {
  every frame {
    k += 1
    if k < 6 { spawn K(a: n) in ks }
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused(
        "rv159-kinddef",
        src,
        &ticks(8),
        "a field default it cannot fold",
    );
}

/// A constant subscript read, then a later default that writes the
/// element.
#[test]
fn rv159_constant_subscript_read_before_a_default_writes_it() {
    let src = r#"game RvIndex { target: dmg, edition: 1 }
var arr: u8[2] = [1, 2]
var o1: u8 = 0
proc bump() -> u8 {
  arr[0] += 1
  return arr[0]
}
record Q { b: u8 = bump() }
scene S {
  every frame {
    o1 = arr[0] + Q().b
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-index", src, &ticks(4));
}

/// A variable subscript read, then a later default that writes the
/// element.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_variable_subscript_read_before_a_default_writes_it() {
    let src = r#"game RvIndexV { target: dmg, edition: 1 }
var arr: u8[2] = [1, 2]
var i: u8 = 1
var o1: u8 = 0
proc bump() -> u8 {
  arr[1] += 1
  return arr[1]
}
record Q { b: u8 = bump() }
scene S {
  every frame {
    o1 = arr[i] + Q().b
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-indexv", src, &ticks(4));
}

/// `kk?.v ?? 0`, an optional field of a stored reference, then a later
/// default that writes that field.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_optional_field_read_before_a_default_writes_it() {
    let src = r#"game RvOptField { target: dmg, edition: 1 }
var o1: u8 = 0
var kk: K? = none
actor K 8x8 {
  v: u8 = 5
}
proc bump() -> u8 {
  if let h = kk { h.v += 1 }
  return 1
}
record Q { b: u8 = bump() }
scene S {
  kk = spawn K()
  every frame {
    o1 = (kk?.v ?? 0) + Q().b
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv159-optfield", src, &ticks(5), "a `??` as a value");
}

/// A union payload field's default runs a proc (DefaultOf::Payload, which
/// composite::default_of answers None for).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_payload_default_runs_after_the_earlier_read() {
    let src = r#"game RvPay { target: dmg, edition: 1 }
var n: u8 = 1
var o1: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
union U { A(x: u8 = bump()), B }
record H { a: u8, u: U }
var out: H = H(a: 0, u: U.B)
scene S {
  every frame {
    out = H(a: n, u: U.A())
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv159-pay", src, &ticks(4), "a `var` holding");
}

/// A whole record read by name, then a later default that writes it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_whole_record_read_before_a_default_writes_it() {
    let src = r#"game RvWhole { target: dmg, edition: 1 }
record P { a: u8 = 0, c: u8 = 0 }
var p: P = P(a: 1, c: 2)
proc bump() -> u8 {
  p.a += 1
  return 1
}
record Q { b: u8 = bump() }
record R { p: P, q: Q }
var out: R = R(p: P(a: 0, c: 0), q: Q(b: 0))
scene S {
  every frame {
    out = R(p: p, q: Q())
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-whole", src, &ticks(4));
}

/// A script's local reference to the oldest member, read after a spawn
/// in the same statement list replaces it. No `var` or field holds a
/// reference, so refs.rs picks the address-only form (ends.rs ▸
/// stores_ref: "a script's locals end within the tick"), but a
/// replacement frees and refills the slot within the tick: the
/// interpreter reads `none`, the ROM the new member.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_local_reference_to_the_replaced_member_reads_none() {
    let src = r#"game RvLocalRef { target: dmg, edition: 1 }
var k: u8 = 0
var seen: u8 = 0
var lastv: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
fn first_spark() -> Spark? {
  for s in sparks { return s }
  return none
}
proc look(h: Spark?) {
  if let x = h {
    seen += 1
    lastv = x.v
  }
}
scene S {
  every frame {
    k += 1
    let h = first_spark()
    spawn Spark(v: k) in sparks
    look(h)
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-localref", src, &ticks(6));
}

/// The same as the local reference probe, with a `var` holding a
/// reference so refs.rs picks the checked form.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_local_reference_to_the_replaced_member_checked_form() {
    let src = r#"game RvLocalRef2 { target: dmg, edition: 1 }
var k: u8 = 0
var seen: u8 = 0
var lastv: u8 = 0
var keep: Spark? = none
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
fn first_spark() -> Spark? {
  for s in sparks { return s }
  return none
}
proc look(h: Spark?) {
  if let x = h {
    seen += 1
    lastv = x.v
  }
}
scene S {
  every frame {
    k += 1
    let h = first_spark()
    spawn Spark(v: k) in sparks
    look(h)
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-localref2", src, &ticks(6));
}

/// A `for` item's `alive` after its own replacement by a spawn in the
/// body, with a `var` holding a reference so refs.rs picks the checked
/// form: the item's generation is read from its slot at use (refs.rs ▸
/// held_as, the `for` item arm), so after its replacement the ROM sees
/// the new member where the interpreter's item reads `none`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_for_item_alive_after_its_replacement() {
    let src = r#"game RvForAlive { target: dmg, edition: 1 }
var k: u8 = 0
var alive_after: u8 = 0
proc look(h: Spark?) {
  if let x = h { alive_after += x.v }
}
var keep: Spark? = none
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
scene S {
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
    if k == 4 {
      for s in sparks {
        spawn Spark(v: 50) in sparks
        look(s)
      }
    }
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-foralive", src, &ticks(7));
}

/// The same with no stored reference (the address-only form).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_for_item_alive_after_its_replacement_address_form() {
    let src = r#"game RvForAlive2 { target: dmg, edition: 1 }
var k: u8 = 0
var alive_after: u8 = 0
proc look(h: Spark?) {
  if let x = h { alive_after += x.v }
}
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
scene S {
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
    if k == 4 {
      for s in sparks {
        spawn Spark(v: 50) in sparks
        look(s)
      }
    }
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv159-foralive2", src, &ticks(7), "a `for` item as a value");
}

/// `arr[i] = Q().b`, the default writing `i`: a construction counts as a
/// pure right side (question 743 (a)), so the place is read before the
/// value, left to right, and the store lands at `arr[0]` on both
/// executors. The comparison did not read `arr`, an array, until question
/// 925 (a) traced its elements (rulings ▸ Hundred-eighteenth round 1); it
/// then diverged at tick 1, the ROM evaluating the value first and writing
/// `arr[1]` (04, Revision 999; leaf `zkgx2s`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_indexed_assignment_reads_its_index_before_the_value() {
    let src = r#"game RvAssignAt { target: dmg, edition: 1 }
var arr: u8[2] = [0, 0]
var i: u8 = 0
proc bump() -> u8 {
  i = 1
  return 7
}
record Q { b: u8 = bump() }
scene S {
  every frame {
    i = 0
    arr[i] = Q().b
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-assignat", src, &ticks(3));
}

/// The compound form, `arr[i] += Q().b`: diverges as the plain form does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_indexed_compound_assignment_reads_its_index_before_the_value() {
    let src = r#"game RvAssignAt2 { target: dmg, edition: 1 }
var arr: u8[2] = [0, 0]
var i: u8 = 0
proc bump() -> u8 {
  i = 1
  return 7
}
record Q { b: u8 = bump() }
scene S {
  every frame {
    i = 0
    arr[i] += Q().b
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-assignat2", src, &ticks(3));
}

/// A record array element's field, `recs[i].a = Q().b`: diverges as the
/// plain form does, at `vars.recs[0].a`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_indexed_field_assignment_reads_its_index_before_the_value() {
    let src = r#"game RvAssignAt3 { target: dmg, edition: 1 }
record P { a: u8 = 0, c: u8 = 0 }
var recs: P[2] = [P(), P()]
var i: u8 = 0
proc bump() -> u8 {
  i = 1
  return 7
}
record Q { b: u8 = bump() }
scene S {
  every frame {
    i = 0
    recs[i].a = Q().b
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv159-assignat3", src, &ticks(3), "a `var` holding");
}

/// A `for` over a full `recycle` pool whose first item's spawn replaces a
/// later item (the spawn order differs from the slot order after a phase
/// 5 free): the walk then meets that slot holding a pending member.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_for_body_replaces_a_later_item() {
    let src = r#"game RvForLater { target: dmg, edition: 1 }
var k: u8 = 0
var walked: u8 = 0
var acc: u8 = 0
var keep: Spark? = none
actor Spark 8x8 {
  v: u8 = 0
  every frame {
    if k == 4 && v == 1 { kill }
  }
}
pool sparks: Spark[3] recycle
proc look(h: Spark?) {
  if let x = h { acc += x.v }
}
scene S {
  every frame {
    k += 1
    if k <= 3 || k == 5 { spawn Spark(v: k) in sparks }
    if k == 7 {
      for s in sparks {
        walked += 1
        look(s)
        spawn Spark(v: 50 + walked) in sparks
      }
    }
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-forlater", src, &ticks(10));
}

/// A member's code constructs a record whose field default runs a proc
/// that emits; the scene's handler spawns into the member's own full
/// `recycle` pool, so the replaced member may be the emitter, running up
/// the stack (04 ▸ 3, Revision 216). recycles.rs ▸ may_replace_running
/// walks calls through reach.rs, which did not follow a record default,
/// so it missed the emit, and the probe was refused only because `emit`
/// in a proc is not lowered. Leaf NTixAa made the walk follow defaults,
/// so the spawn is refused as one that may replace a running member.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_emit_through_a_record_default_reaches_a_recycling_spawn() {
    let src = r#"game RvEmitDef { target: dmg, edition: 1 }
var k: u8 = 0
var after: u8 = 0
var got: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  every frame {
    if v == 1 && k == 3 {
      let q = Q()
      after += 1
      got = q.b
    }
  }
}
pool sparks: Spark[2] recycle
proc ping() -> u8 {
  emit boom
  return 5
}
record Q { b: u8 = ping() }
scene S {
  on boom { spawn Spark(v: 9) in sparks }
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
  }
  loop { yield }
}
start S
"#;
    crate::rv114_probes::agrees_or_is_refused(
        "rv159-emitdef",
        src,
        &ticks(6),
        "from code its own members can run",
    );
}

/// A `when` condition, a handler's trigger lowered outside any statement
/// (so outside `Lower::stmt`'s pinning), whose right side's default
/// writes the left side's source.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_when_condition_reads_before_its_default() {
    let src = r#"game RvWhen { target: dmg, edition: 1 }
var n: u8 = 1
var o1: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
scene S {
  when n == Q().b { o1 += 1 }
  every frame {
    n = 1
  }
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv159-when", src, &ticks(5), "a `when` edge handler");
}

/// Twelve pinned reads in one construction, past patterns.md §1's eight
/// temporary bytes, then a default that writes them all.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_many_pinned_reads_spill_in_order() {
    let src = r#"game RvSpill { target: dmg, edition: 1 }
var a: u8 = 1
var b: u8 = 2
var c: u8 = 3
var d: u8 = 4
var e: u16 = 500
var f: u16 = 600
var g: u16 = 700
var h: u8 = 8
proc bump() -> u8 {
  a += 1
  b += 1
  c += 1
  d += 1
  e += 1
  f += 1
  g += 1
  h += 1
  return 1
}
record Q { b: u8 = bump() }
record W { a: u8, b: u8, c: u8, d: u8, e: u16, f: u16, g: u16, h: u8, q: Q }
var out: W = W(a: 0, b: 0, c: 0, d: 0, e: 0, f: 0, g: 0, h: 0, q: Q(b: 0))
var sum: u16 = 0
scene S {
  every frame {
    out = W(a: a, b: b, c: c, d: d, e: e, f: f, g: g, h: h, q: Q())
    sum = e + f + g + (Q().b as u16)
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-spill", src, &ticks(4));
}

/// Phase 4: A's `on hit B` replaces B (a pool of one) with a new member at
/// the same place, before B's side of the pair is tested; the new member
/// is pending, so its side fires nothing on the interpreter.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_hit_handler_replaces_the_other_side_in_place() {
    let src = r#"game RvHit { target: dmg, edition: 1 }
var ahits: u8 = 0
var bhits: u8 = 0
actor A 8x8 {
  on hit B {
    ahits += 1
    if ahits < 4 { spawn B(pos: (10, 8), v: ahits) in bs }
  }
}
actor B 8x8 {
  v: u8 = 0
  on hit A { bhits += 1 }
}
pool bs: B[1] recycle
scene S {
  spawn A(pos: (8, 8))
  spawn B(pos: (10, 8)) in bs
  loop { wait 1 }
}
start S
"#;
    must_agree("rv159-hit", src, &ticks(8));
}

/// The same, the new member placed away from A.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_hit_handler_replaces_the_other_side_elsewhere() {
    let src = r#"game RvHit2 { target: dmg, edition: 1 }
var ahits: u8 = 0
var bhits: u8 = 0
actor A 8x8 {
  on hit B {
    ahits += 1
    spawn B(pos: (80, 80), v: ahits) in bs
  }
}
actor B 8x8 {
  v: u8 = 0
  on hit A { bhits += 1 }
}
pool bs: B[2] recycle
scene S {
  spawn A(pos: (8, 8))
  spawn B(pos: (10, 8)) in bs
  spawn B(pos: (40, 40)) in bs
  loop { wait 1 }
}
start S
"#;
    must_agree("rv159-hit2", src, &ticks(8));
}

/// A pool shared by two scenes: scene A fills it part way and goes to B,
/// which fills and overfills it, then back to A.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_recycle_pool_across_scene_changes() {
    let src = r#"game RvScenes { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[3] recycle
scene A {
  every frame {
    k += 1
    spawn Spark(v: k) in sparks
    if k == 2 || k == 12 { goto B }
  }
  loop { yield }
}
scene B {
  every frame {
    k += 1
    spawn Spark(v: k + 100) in sparks
    if k == 8 { goto A }
  }
  loop { yield }
}
start A
"#;
    must_agree("rv159-scenes", src, &ticks(20));
}

/// Kills in the middle of the spawn order freed by phase 5, then
/// replacements: the order must close up over the freed indices.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv159_recycle_after_middle_frees() {
    let src = r#"game RvMid { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  every frame {
    if k == 6 && (v == 2 || v == 4) { kill }
  }
}
pool sparks: Spark[4] recycle
scene S {
  every frame {
    k += 1
    if k <= 4 || k >= 7 { spawn Spark(v: k) in sparks }
  }
  loop { yield }
}
start S
"#;
    must_agree("rv159-mid", src, &ticks(16));
}
