//! Review rv94-results' probes of ldh-opt results.rs (commit b9c4d376):
//! a routine's result written where its one caller copies it, and a
//! returned local built in place. Each program is built through gbcli and
//! compared with the interpreter; `fired` reports which routines write a
//! place outside their own frame (the rewrite into a caller) so a probe
//! that agrees only because the pass never fired is visible.

use ldh_ir::lir::{Op, Operand, Program};

use crate::rv114_probes::{must_agree, ticks};

fn lowered(name: &str, source: &str) -> Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The routines that, optimized, write a byte of another routine's frame
/// (by the lowering's frames) which is not the frame of a routine they
/// call in the lowering: the into-the-caller rewrite's mark.
fn fired(before: &Program, after: &Program) -> Vec<(String, Vec<u16>)> {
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

fn probe(name: &str, source: &str, n: u32) {
    let before = lowered(name, source);
    let p = crate::built_roms::optimized(before.clone());
    eprintln!("{name}: fired {:?}", fired(&before, &p));
    if std::env::var("RV94_DUMP").is_ok() {
        for r in &p.routines {
            eprintln!("== {} {:?}", r.name, r.frame);
            for (i, b) in r.blocks.iter().enumerate() {
                eprintln!("  b{i}: {:?} -> {:?}", b.ops, b.term);
            }
        }
    }
    must_agree(name, source, &ticks(n));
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

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_destination_fields_passed_back_in() {
    probe("fieldsback", FIELDS_BACK, 30);
}

/// A result copied into another call's argument slot: `use2(mk(k), k)`
/// and `use2(k, mk2(k))`, from a routine and from a script.
const INTO_ARGS: &str = r"game IntoArgs { target: dmg, edition: 1 }
var o1: u8 = 0
var o2: u8 = 0
var o3: u8 = 0
fn mk(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z +% 3
  if w > 50 { w = 2 }
  return w
}
fn mk2(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z +% 5
  if w > 60 { w = 9 }
  return w
}
fn mk3(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z *% 3
  if w > 70 { w = 4 }
  return w
}
fn use2(x: u8, y: u8) -> u8 {
  var z = x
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var r = z +% y
  if r > 99 { r = 1 }
  return r
}
fn use3(x: u8, y: u8) -> u8 {
  var z = y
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var r = z +% x
  if r > 99 { r = 1 }
  return r
}
fn mk4(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  return use3(z, a)
}
fn mk5(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z +% 9
  if w > 40 { w = 7 }
  return w
}
proc run(k: u8) -> u8 {
  let a = use2(mk(k), k)
  let b = use2(k, mk2(a))
  let c = use3(mk5(b), mk4(a))
  return a +% b +% c
}
scene Main {
  every frame {
    o1 = run(o1 +% 1)
    o2 = use2(mk3(o2), o1)
    o3 +%= 1
  }
}
start Main
";

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_result_into_another_calls_argument() {
    probe("intoargs", INTO_ARGS, 40);
}

/// A result that returns early on one path, and a local with two returns
/// chained into a caller whose destination is read in the loop first.
const EARLY: &str = r"game Early { target: dmg, edition: 1 }
var pad: u8 = 0
record P { a: u8 = 1, b: u8 = 2 }
var o: u8 = 0
var seen: u8 = 0
proc pick(a: u8) -> P {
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
  if a > 5 { return P(a: 9, b: a) }
  q.a = a
  q.b = a +% 1
  return q
}
proc acc(v: u8, d: u8) -> u8 {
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
  var w = v +% d
  if w > 80 { w = 0 }
  return w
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
  var acc_v: u8 = 2
  var t: u8 = 0
  var s: u8 = 0
  while t < 5 max 5 {
    s +%= acc_v
    acc_v = acc(acc_v, k)
    t += 1
  }
  let p = pick(k % 9)
  return s +% p.a +% p.b +% acc_v
}
scene Main {
  every frame {
    o = run(o +% 1)
    seen +%= 1
  }
}
start Main
";

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_early_return_and_loop_read_destination() {
    probe("early", EARLY, 40);
}

/// A callee result into the caller's local while the callee's callee
/// writes state the caller later reads, and a callee that shows text of
/// the result (an effect between the writes).
const EFFECTS: &str = r"game Effects { target: dmg, edition: 1 }
var pad: u8 = 0
record P { a: u8 = 1, b: u8 = 2 }
var g: u8 = 0
var o: u8 = 0
proc bumpg(v: u8) -> u8 {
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
  g +%= v
  return g
}
proc mk(a: u8) -> P {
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
  q.a = bumpg(a)
  q.b = g +% q.a
  g +%= 1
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
  var h = P()
  h = mk(k)
  return h.a +% h.b +% g
}
scene Main {
  every frame {
    o = run(o)
  }
}
start Main
";

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_results_beside_state_writes() {
    probe("effects", EFFECTS, 30);
}

/// A field default computed through a helper called once, and the same
/// helper shape in frame code.
const DEFAULTS: &str = r"game Defaults { target: dmg, edition: 1 }
var o: u8 = 0
var o2: u8 = 0
var n: u8 = 0
fn helper(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z +% 11
  if w > 30 { w = 3 }
  return w
}
fn seed(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  return helper(z)
}
fn seed2(a: u8) -> u8 {
  var z = a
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
  z = z *% 5 +% 2
  z = z ^ 51
  z = z *% 7 +% 3
  z = z ^ 17
  z = z *% 3 +% 4
  z = z ^ 34
  var w = z +% 1
  if w > 20 { w = 5 }
  return w
}
actor A 8x8 {
  x: u8 = seed(n)
  y: u8 = seed2(n)
  every frame {
    o +%= x +% y
    x +%= 1
    o2 = seed2(o)
  }
}
scene Main {
  spawn A()
  every frame {
    n +%= 1
  }
  loop {
    wait 5
    spawn A()
  }
}
start Main
";

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_field_default_through_helper() {
    probe("defaults", DEFAULTS, 40);
}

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

#[test]
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_destination_read_by_its_callee() {
    probe("selfstep", SELF_STEP, 40);
}

/// results_in_place.rs's ALIASES program, verbatim: whether the rewrite
/// fires on it at all.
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
#[ignore = "pre-release: review rv94-results probes (they print whether results.rs fired; see leaf for asserting it)"]
fn prerelease_rv94r_authors_aliases_program_fires() {
    let before = lowered("aliases", ALIASES);
    let p = crate::built_roms::optimized(before.clone());
    let names: Vec<&str> = p.routines.iter().map(|r| r.name.as_str()).collect();
    eprintln!("aliases: routines {names:?} fired {:?}", fired(&before, &p));
}
