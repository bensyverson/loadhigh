//! Leaf U5nNAn: a routine's returned record written where its one caller
//! copies it, and a local it returns built where it returns it (ldh-opt
//! results.rs), as std.platformer's `touch` and `step` return their `Hit`.
//! Built through gbcli and compared with the interpreter, with the LIR
//! checked to have taken the rewrite, so the agreement is about it.

use ldh_ir::lir::{Op, Operand, Program};

use crate::rv114_probes::{must_agree, ticks};

/// Pads a routine past the inliner's `INLINE_OPS`.
const PAD: &str = "  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n  pad +%= 1\n  pad ^= 5\n  pad +%= 7\n  pad ^= 9\n  pad +%= 3\n  pad ^= 1\n";

fn aliases() -> String {
    ALIASES.replace("// PAD\n", PAD)
}

/// The program lowered, before any pass.
pub(crate) fn lowered(name: &str, source: &str) -> Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// `scan` builds a `Hit` across a loop and returns it; `step` takes it,
/// sets one field and returns it; the actor reads every field.
const CHAIN: &str = r"game Chain { target: dmg, edition: 1 }
record Cell { x: u8 = 0, y: u8 = 0 }
record Hit { ground: bool = false, hazard: bool = false, picked: bool = false, at: Cell = Cell() }
var n: u8 = 0
var hazards: u8 = 0
var picks: u8 = 0
var last: u8 = 0
var grounds: u8 = 0
proc scan(row: u8) -> Hit {
  var h = Hit()
  var c: u8 = 0
  while c < 4 max 4 {
    if (row + c) % 3 == 0 { h.hazard = true }
    if (row + c) % 5 == 0 && !h.picked {
      h.picked = true
      h.at = Cell(x: c, y: row)
    }
    c += 1
  }
  return h
}
proc step(inout k: u8, by: u8) -> Hit {
  k +%= by
  if k > 200 { k = 0 }
  let landed = k % 2 == 0
  var hit = scan(k)
  hit.ground = landed
  if k == 7 { hit.hazard = !hit.hazard }
  return hit
}
actor A 8x8 {
  k: u8 = 0
  every frame {
    let hit = step(&k, 1)
    if hit.hazard { hazards += 1 }
    if hit.picked { picks += 1; last = hit.at.x + hit.at.y }
    if hit.ground { grounds += 1 }
    n = k
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

/// The routines that, optimized, write a byte of another routine's frame
/// (by the lowering's frames) which is not the frame of a routine they
/// call in the lowering: the into-the-caller rewrite's mark.
pub(crate) fn fired(before: &Program, after: &Program) -> Vec<(String, Vec<u16>)> {
    let frame_of = |a: u16| {
        before.routines.iter().position(|r| {
            r.frame.is_some_and(|f| {
                a >= f.address && u32::from(a) < u32::from(f.address) + u32::from(f.bytes)
            })
        })
    };
    let index = |n: &str| before.routines.iter().position(|r| r.name == n);
    let mut out = Vec::new();
    for r in &after.routines {
        let Some(i) = index(&r.name) else { continue };
        let callees: Vec<usize> = before.routines[i]
            .blocks
            .iter()
            .flat_map(|b| &b.ops)
            .filter_map(|op| match op {
                Op::Call { routine, .. } => Some(*routine),
                _ => None,
            })
            .collect();
        let mut v = Vec::new();
        for op in r.blocks.iter().flat_map(|b| &b.ops) {
            if matches!(
                op,
                Op::Addr { .. } | Op::AddrData { .. } | Op::TableAddr { .. }
            ) {
                continue;
            }
            for w in ldh_opt::ops::writes(op) {
                if let Operand::Abs { address, .. } = w
                    && let Some(o) = frame_of(address)
                    && o != i
                    && !callees.contains(&o)
                {
                    v.push(address);
                }
            }
        }
        if !v.is_empty() {
            out.push((r.name.clone(), v));
        }
    }
    out
}

/// The copies in `caller`'s code (in its `return` blocks, with `at_return`)
/// of a value from `callee`'s frame to a place outside it.
fn copies_from(p: &Program, caller: &str, callee: &str, at_return: bool) -> usize {
    let routine = |n: &str| p.routines.iter().find(|r| r.name == n);
    let frame = routine(callee)
        .and_then(|r| r.frame)
        .unwrap_or_else(|| panic!("no frame for {callee}: inlined?"));
    let inside = |o: &Operand| {
        matches!(o, Operand::Abs { address, .. }
            if *address >= frame.address && *address < frame.address + frame.bytes)
    };
    let r = routine(caller).unwrap_or_else(|| panic!("no routine {caller}: inlined?"));
    r.blocks
        .iter()
        .filter(|b| !at_return || matches!(b.term, ldh_ir::lir::Term::Return))
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Copy { src, dst } if inside(src) && !inside(dst)))
        .count()
}

#[test]
fn a_record_returned_through_a_chain_agrees_with_the_interpreter() {
    let (before, after) = both("chain", CHAIN);
    assert!(
        into_caller(&before, &after, "step", "scan"),
        "step copies scan's Hit"
    );
    for r in ["scan", "step"] {
        assert!(built_in_place(&before, &after, r), "{r} copies its local");
    }
    must_agree("chain", CHAIN, &ticks(60));
}

/// Where the rewrite must not apply, or applies beside an alias: a record
/// passed by address whose result goes back to it (`p = swap(p)`), a
/// scalar passed by value whose result goes back to it, a result used
/// twice, a routine called twice in one tick, and a record copied on
/// from the destination.
const ALIASES: &str = r"game Aliases { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u8 = 2 }
var pad: u8 = 0
var outs: u8 = 0
var sum: u8 = 0
var twice: u8 = 0
proc swap(p: P, k: u8) -> P {
// PAD
  var q = P()
  q.a = p.b +% k
  q.b = p.a
  if q.a > 100 { q.a = 0 }
  return q
}
proc bump(v: u8, k: u8) -> u8 {
// PAD
  var w = v +% k
  if w > 90 { w = 1 }
  return w
}
proc run(k: u8) -> u8 {
  var p = P()
  var v: u8 = 3
  var t: u8 = 0
  while t < 3 max 3 {
    p = swap(p, k)
    v = bump(v, p.a)
    t += 1
  }
  let r = swap(p, 1)
  let s = r
  let u = swap(s, 2)
  return r.a +% s.b +% u.a +% u.b +% v
}
actor A 8x8 {
  k: u8 = 0
  every frame {
    k +%= 1
    sum = run(k)
    let x = run(k +% 1)
    let y = run(k +% 2)
    twice = x +% y
    outs += 1
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

/// The copies in `routine`'s `return` blocks from one place of its own
/// frame to another: a local copied to its `ret`.
fn return_copies(p: &Program, routine: &str) -> usize {
    let r = p
        .routines
        .iter()
        .find(|r| r.name == routine)
        .unwrap_or_else(|| panic!("no routine {routine}: inlined?"));
    let frame = r.frame.expect("a frame");
    let inside = |o: &Operand| {
        matches!(o, Operand::Abs { address, .. }
            if *address >= frame.address && *address < frame.address + frame.bytes)
    };
    r.blocks
        .iter()
        .filter(|b| matches!(b.term, ldh_ir::lir::Term::Return))
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Copy { src, dst } if inside(src) && inside(dst)))
        .count()
}

/// Whether the rewrite that builds `routine`'s returned local in its `ret`
/// fired: the lowering copies a local to the `ret` at the `return`, and
/// the optimized routine does not. The programs build the local across a
/// loop or a branch, so forwarding within a block cannot have done it.
fn built_in_place(before: &Program, after: &Program, routine: &str) -> bool {
    return_copies(before, routine) > 0 && return_copies(after, routine) == 0
}

/// Whether the rewrite into the caller's destination fired for `callee`
/// called from `caller`: the lowering copies `callee`'s frame out in
/// `caller`, and the optimized routine does not.
fn into_caller(before: &Program, after: &Program, caller: &str, callee: &str) -> bool {
    copies_from(before, caller, callee, false) > 0 && copies_from(after, caller, callee, false) == 0
}

/// The program lowered and optimized, for shape checks that need both.
fn both(name: &str, source: &str) -> (Program, Program) {
    let before = lowered(name, source);
    let after = crate::built_roms::optimized(before.clone());
    (before, after)
}

/// Padded past inlining, `swap` and `bump` stay routines. Both build their
/// local in place; no result goes into the caller's destination: `swap`
/// is called four times and `bump` writes into a `v` its caller reads.
fn aliases_shape(before: &Program, after: &Program) {
    for r in ["swap", "bump", "run"] {
        assert!(built_in_place(before, after, r), "{r} copies its local");
    }
    assert_eq!(fired(before, after), [], "a result went into a caller");
    assert!(copies_from(after, "run", "swap", false) > 0);
    assert!(copies_from(after, "run", "bump", false) > 0);
}

/// `step` builds its local in place and `run`'s `h = step(..)` takes the
/// result in `h`.
fn fields_back_shape(before: &Program, after: &Program) {
    assert!(
        built_in_place(before, after, "step"),
        "step copies its local"
    );
    assert!(
        into_caller(before, after, "run", "step"),
        "run copies step's result"
    );
}

/// `stepv`, given the fields by value, writes `g` itself; `step`, which
/// reads `h` by address while it builds the result, keeps its copy.
fn self_step_shape(before: &Program, after: &Program) {
    for r in ["step", "stepv"] {
        assert!(built_in_place(before, after, r), "{r} copies its local");
    }
    assert!(
        into_caller(before, after, "run", "stepv"),
        "run copies stepv's result"
    );
    assert!(
        !into_caller(before, after, "run", "step"),
        "step wrote through its own argument"
    );
    assert!(copies_from(after, "run", "step", false) > 0);
}

#[test]
fn the_aliases_program_declines_the_caller_rewrite_and_builds_in_place() {
    let (before, after) = both("aliases", &aliases());
    aliases_shape(&before, &after);
}

#[test]
fn the_fields_back_program_takes_both_rewrites() {
    let (before, after) = both("fieldsback", FIELDS_BACK);
    fields_back_shape(&before, &after);
}

#[test]
fn the_self_step_program_takes_the_rewrite_only_where_it_is_safe() {
    let (before, after) = both("selfstep", SELF_STEP);
    self_step_shape(&before, &after);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_results_beside_aliases_agree_with_the_interpreter() {
    let (before, after) = both("aliases", &aliases());
    aliases_shape(&before, &after);
    must_agree("aliases", &aliases(), &ticks(40));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_results_destination_fields_passed_back_agree_with_the_interpreter() {
    let (before, after) = both("fieldsback", FIELDS_BACK);
    fields_back_shape(&before, &after);
    must_agree("fieldsback", FIELDS_BACK, &ticks(30));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_results_destination_read_by_its_callee_agrees_with_the_interpreter() {
    let (before, after) = both("selfstep", SELF_STEP);
    self_step_shape(&before, &after);
    must_agree("selfstep", SELF_STEP, &ticks(40));
}

/// `h = step(h.b, h.a)`: the destination's fields passed by value, the
/// result built in a local over a loop, then copied back to `h` in a loop.
const FIELDS_BACK: &str = r"game FieldsBack { target: dmg, edition: 1 }
var pad: u8 = 0
record P { a: u8 = 1, b: u8 = 2 }
var outa: u8 = 0
var outb: u8 = 0
proc step(x: u8, y: u8) -> P {
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  var q = P()
  q.a = y +% 1
  var i: u8 = 0
  while i < 3 max 3 {
    q.b = x +% q.a +% i
    i += 1
  }
  return q
}
proc run(k: u8) -> u8 {
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  pad +%= 1
  pad ^= 5
  pad +%= 7
  pad ^= 9
  pad +%= 3
  pad ^= 1
  var h = P(a: k, b: 7)
  var t: u8 = 0
  while t < 4 max 4 {
    h = step(h.b, h.a)
    t += 1
  }
  return h.a +% h.b
}
scene Main {
  every frame {
    outa = run(outa +% 1)
    outb +%= 1
  }
}
start Main
";

/// The brief's `h = step(h)`: the callee reads its argument's fields
/// after writing a result field, by address (a record) and by value (each
/// field passed), with routines too big to inline; and a result kept in a
/// local across a second call of another routine that writes its own.
const SELF_STEP: &str = r"game SelfStep { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u8 = 2, c: u8 = 3 }
var o: u8 = 0
var o2: u8 = 0
fn step(p: P, k: u8) -> P {
  var z = k
  z = z *% 3 +% 1
  z = z ^ 90
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  z = z *% 3 +% 1
  z = z ^ 90
  var q = P()
  q.a = p.b +% z
  q.b = p.a +% q.a
  q.c = p.c +% p.a +% q.b
  return q
}
fn stepv(a: u8, b: u8, c: u8) -> P {
  var z = c
  z = z *% 3 +% 1
  z = z ^ 90
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  z = z *% 3 +% 1
  z = z ^ 90
  var q = P()
  q.a = b +% z
  q.b = a +% q.a
  q.c = c +% a +% q.b
  return q
}
proc run(k: u8) -> u8 {
  var h = P(a: k, b: 7, c: 9)
  var g = P(a: 2, b: k, c: 4)
  var t: u8 = 0
  while t < 3 max 3 {
    h = step(h, t)
    g = stepv(g.c, g.a, g.b)
    t += 1
  }
  return h.a +% h.b +% h.c +% g.a +% g.b +% g.c
}
scene Main {
  every frame {
    o = run(o +% 1)
    o2 +%= 1
  }
}
start Main
";
