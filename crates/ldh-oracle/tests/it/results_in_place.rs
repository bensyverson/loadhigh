//! Leaf U5nNAn: a routine's returned record written where its one caller
//! copies it, and a local it returns built where it returns it (ldh-opt
//! results.rs), as std.platformer's `touch` and `step` return their `Hit`.
//! Built through gbcli and compared with the interpreter, with the LIR
//! checked to have taken the rewrite, so the agreement is about it.

use ldh_ir::lir::{Op, Operand, Program};

use crate::rv114_probes::{must_agree, ticks};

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

/// The program lowered and optimized as the oracle builds it.
fn optimized(name: &str, source: &str) -> Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    crate::built_roms::optimized(lir)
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
    let p = optimized("chain", CHAIN);
    assert_eq!(
        copies_from(&p, "step", "scan", false),
        0,
        "step copies scan's Hit"
    );
    assert_eq!(
        copies_from(&p, "scan", "scan", true),
        0,
        "scan copies its local"
    );
    assert_eq!(
        copies_from(&p, "step", "step", true),
        0,
        "step copies its hit"
    );
    must_agree("chain", CHAIN, &ticks(60));
}

/// Where the rewrite must not apply, or applies beside an alias: a record
/// passed by address whose result goes back to it (`p = swap(p)`), a
/// scalar passed by value whose result goes back to it, a result used
/// twice, a routine called twice in one tick, and a record copied on
/// from the destination.
const ALIASES: &str = r"game Aliases { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u8 = 2 }
var outs: u8 = 0
var sum: u8 = 0
var twice: u8 = 0
fn swap(p: P, k: u8) -> P {
  var q = P()
  q.a = p.b +% k
  q.b = p.a
  if q.a > 100 { q.a = 0 }
  return q
}
fn bump(v: u8, k: u8) -> u8 {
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

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_results_beside_aliases_agree_with_the_interpreter() {
    must_agree("aliases", ALIASES, &ticks(40));
}
