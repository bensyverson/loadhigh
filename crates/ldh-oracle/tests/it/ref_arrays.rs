//! Arrays of checked references held in temporaries, where an element is two
//! leaves (its address and its slot's generation; refs.rs), not one: built
//! through gbcli and compared with the interpreter.

use crate::rv113_probes::{Outcome, TEN, must_agree, run};

/// Three live `C`s with different `hp`, a stored reference (so the program
/// keeps references checked) and `out`, which each scene body writes.
fn game(name: &str, top: &str, body: &str) -> String {
    format!(
        r"game {name} {{ target: dmg, edition: 1 }}
var keep: C? = none
var out: u16 = 0
var n: u8 = 1
actor C 8x8 {{
  hp: u8 = 1
  loop {{ yield }}
}}
pool ps: C[4]
{top}
scene S {{
  spawn C(hp: 10) in ps
  spawn C(hp: 20) in ps
  spawn C(hp: 30) in ps
  yield
{body}
  loop {{ yield }}
}}
start S
"
    )
}

/// Kills a member, so a reference's actor can end.
const KILL: &str = "  if let k = ps[2] { kill k }";

fn agrees(case: &str, top: &str, body: &str) {
    must_agree(case, &game("RefArrays", top, body), TEN);
}

#[test]
fn a_constant_index_reads_its_own_element() {
    agrees(
        "ref-array-const",
        "",
        &format!(
            r"  var rs: C?[3] = [ps.first, ps[0], ps[1]]
  if let c = rs[2] {{ c.hp +%= 1 }}
  var two: C?[2] = [ps[0], ps[1]]
  if let c = two[1] {{ out = c.hp as u16 }}
{KILL}"
        ),
    );
}

/// A spawn that replaces a member bumps its generation within the tick: an
/// element naming it reads `none` however it is read.
#[test]
fn an_element_of_a_replaced_member_reads_none() {
    must_agree(
        "ref-array-replaced",
        r"game RefArraysStale { target: dmg, edition: 1 }
var out: u16 = 0
var n: u8 = 1
actor C 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool ps: C[2] recycle
scene S {
  spawn C(hp: 10) in ps
  spawn C(hp: 20) in ps
  yield
  var rs: C?[2] = [ps[0], ps[1]]
  spawn C(hp: 30) in ps
  if let c = rs[0] { out = c.hp as u16 } else { out = 999 }
  if let c = rs[1] { out = out *% 31 +% c.hp as u16 }
  if rs[0].alive { out +%= 1 }
  if rs[0] == none { out +%= 2 }
  let a = rs[0]
  if let c = a { out +%= c.hp as u16 }
  let b = if n == 1 { rs[0] } else { rs[1] }
  if b == none { out +%= 4 }
  out = out *% 31 +% (((rs[0] ?? rs[1])?.hp ?? 0) as u16)
  loop { yield }
}
start S
",
        TEN,
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_elements_value_everywhere() {
    agrees(
        "ref-array-values",
        "",
        r"  var rs: C?[2] = [ps[0], ps[1]]
  if rs[1].alive { out +%= 1 }
  out = out *% 31 +% (rs[1]?.hp ?? 77) as u16
  if rs[1] != none { out +%= 2 }
  if rs[1] == ps[1] { out +%= 4 }
  if rs[0] != rs[1] { out +%= 8 }
  let same = rs[1] == ps[1]
  if same { out +%= 16 }
  if let c = rs[0] ?? rs[1] { out = out *% 31 +% c.hp as u16 }
  let x = rs[1]
  if let c = x { out = out *% 31 +% c.hp as u16 }
  let y = if n == 1 { rs[1] } else { rs[0] }
  if let c = y { out = out *% 31 +% c.hp as u16 }
  keep = rs[1]
  if let c = keep { out = out *% 31 +% c.hp as u16 }
  if let c = rs[1] {
    rs[1] = rs[0]
    out = out *% 31 +% c.hp as u16
  }
  if let c = rs[0] {
    rs[0] = none
    out = out *% 31 +% c.hp as u16
  }
  if rs[0] == none { out +%= 32 }
  if let k = rs[1] { kill k }",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_element_passed_on() {
    agrees(
        "ref-array-passed",
        r"event E(a: C?)
proc p(x: C?) { if let c = x { out = out *% 31 +% c.hp as u16 } }
fn h(x: C?) -> u8 { return x?.hp ?? 99 }
record R { c: C?, d: C? }
union U { empty, one(c: C?) }
actor D 8x8 {
  t: C? = none
  loop {
    if let c = t { c.hp +%= 1 }
    yield
  }
}
pool qs: D[2]",
        &format!(
            r"  var rs: C?[2] = [ps[0], ps[1]]
  p(rs[1])
  out = out *% 31 +% h(rs[1]) as u16
  emit E(rs[1])
  let r = R(c: rs[1], d: rs[0])
  if let c = r.c {{ out = out *% 31 +% c.hp as u16 }}
  let u = U.one(c: rs[1])
  match u {{
    .empty => {{ out +%= 1 }}
    .one(c) => {{ if let k = c {{ out = out *% 31 +% k.hp as u16 }} }}
  }}
  spawn D(t: rs[1]) in qs
  yield
  for c in ps {{ out = out *% 31 +% c.hp as u16 }}
{KILL}"
        )
        .replace(
            "var rs",
            "on E(a) { if let c = a { out = out *% 31 +% c.hp as u16 } }\n  var rs",
        ),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_writes_and_copies_of_the_arrays() {
    agrees(
        "ref-array-writes",
        "fn pick(i: u8) -> C? { return ps[i] }",
        &format!(
            r"  var rs: C?[3] = [ps[0], ps[1], none]
  rs[2] = ps[2]
  rs[0] = rs[1]
  rs[1] = none
  if let c = rs[0] {{ out = c.hp as u16 }}
  if rs[1] == none {{ out +%= 1 }}
  if let c = rs[2] {{ out = out *% 31 +% c.hp as u16 }}
  var two: C?[2] = [ps[0], ps[1]]
  two = [two[1], two[0]]
  if let c = two[0] {{ out = out *% 31 +% c.hp as u16 }}
  if let c = two[1] {{ out = out *% 31 +% c.hp as u16 }}
  var copy = two
  two[1] = ps[2]
  if let c = copy[1] {{ out = out *% 31 +% c.hp as u16 }}
  var empty: C?[2] = [none, none]
  empty[1] = ps[1]
  if let c = empty[1] {{ out = out *% 31 +% c.hp as u16 }}
  let some: C?[3] = [none, ps[1], none]
  if let c = some[1] {{ out = out *% 31 +% c.hp as u16 }}
  if some[2] == none {{ out +%= 3 }}
  var ruled: C?[3] = [for i in 0..3: ps[1]]
  ruled[0] = none
  if let c = ruled[2] {{ out = out *% 31 +% c.hp as u16 }}
  var nones: C?[3] = [for i in 0..3: none]
  nones[2] = ps[2]
  if let c = nones[2] {{ out = out *% 31 +% c.hp as u16 }}
  var called: C?[2] = [pick(0), pick(1)]
  if let c = called[0] {{ out = out *% 31 +% c.hp as u16 }}
  var big: C?[8] = [ps[0], ps[1], ps[2], none, ps[0], ps[1], ps[2], none]
  big[7] = big[5]
  if let c = big[6] {{ out = out *% 31 +% c.hp as u16 }}
  if let c = big[7] {{ out = out *% 31 +% c.hp as u16 }}
{KILL}"
        ),
    );
}

/// A constant's elements are `none`, read three bytes apart: at a constant
/// index, and at a computed one by `any`, `all`, `for` and an index.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_constant_array_of_none() {
    agrees(
        "ref-array-constant",
        r"let N: C?[3] = [for i in 0..3: none]
fn empties() -> u8 {
  var k: u8 = 0
  for r in N { if r == none { k += 1 } }
  return k
}",
        &format!(
            r"  if N[2] == none {{ out +%= 1 }}
  if N[n % 3] == none {{ out +%= 2 }}
  if any(N, it == none) {{ out +%= 4 }}
  if all(N, it == none) {{ out +%= 8 }}
  for r in N {{ if r == none {{ out +%= 16 }} }}
  out = out *% 31 +% empties() as u16
  var rs = N
  rs[2] = ps[2]
  if let c = rs[2] {{ out = out *% 31 +% c.hp as u16 }}
  if rs[1] == none {{ out +%= 1 }}
{KILL}"
        ),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_arrays_in_actors_and_walks_and_handlers() {
    agrees(
        "ref-array-owners",
        r"event E()
actor W 8x8 {
  loop {
    if let a = ps.first {
      var rs: C?[2] = [none, a]
      if let c = rs[1] { c.hp +%= 1 }
    }
    var mine: W?[2] = [none, self]
    if let w = mine[1] { w.pos.x += 1 }
    yield
  }
}
pool ws: W[2]",
        &format!(
            r"  on E {{
    if let a = ps.first {{
      var hs: C?[2] = [none, a]
      if let c = hs[1] {{ c.hp +%= 3 }}
    }}
  }}
  for c in ps {{
    var pair: C?[2] = [none, c]
    if let d = pair[1] {{ out = out *% 31 +% d.hp as u16 }}
  }}
  spawn W() in ws
  spawn W() in ws
  emit E()
  yield
  yield
{KILL}"
        ),
    );
}

/// Protocol references as elements, and an element converted to one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_protocol_elements() {
    agrees(
        "ref-array-protocol",
        r"protocol Hit { hp: u8 }
actor Z: Hit 8x8 {
  hp: u8 = 9
  loop { yield }
}
pool zs: Z[2]",
        &format!(
            r"  spawn Z() in zs
  yield
  if let a = zs[0] {{
    if let b = ps[1] {{
      out = b.hp as u16
      var rs: Hit?[2] = [none, a]
      if let h = rs[1] {{ out = out *% 31 +% h.hp as u16 }}
      var zr: Z?[2] = [none, a]
      let h: Hit? = zr[1]
      if let z = h {{ out = out *% 31 +% z.hp as u16 }}
    }}
  }}
{KILL}"
        ),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_arrays_of_records_holding_references() {
    agrees(
        "ref-array-records",
        "record R { c: C?, x: u8 }",
        &format!(
            r"  var rs: R[3] = [R(c: ps[0], x: 1), R(c: ps[1], x: 2), R(c: ps[2], x: 3)]
  if let c = rs[2].c {{ out = c.hp as u16 }}
  rs[1] = rs[2]
  rs[0].c = rs[1].c
  let r = rs[0]
  if let c = r.c {{ out = out *% 31 +% c.hp as u16 }}
  for e in rs {{
    if let c = e.c {{ out = out *% 31 +% c.hp as u16 +% e.x as u16 }}
  }}
  if any(rs, it.c == none) {{ out +%= 1 }}
{KILL}"
        ),
    );
}

/// What reads an array of checked references by a computed index, or needs
/// it laid out in a frame or a record, is still refused by name.
#[test]
fn the_forms_not_built_stay_refused() {
    let local = "  var rs: C?[2] = [ps[0], ps[1]]\n";
    for (case, top, body) in [
        ("computed-read", "", "if let c = rs[n % 2] { out = 1 }"),
        ("computed-write", "", "rs[n % 2] = ps[2]"),
        ("computed-value", "", "let x = rs[n % 2]"),
        ("for", "", "for r in rs { if r == none { out = 1 } }"),
        ("any", "", "if any(rs, it == none) { out = 1 }"),
        ("across-wait", "", "yield\n  if rs[1] == none { out = 1 }"),
        ("argument", "proc p(xs: C?[2]) { out = 1 }", "p(rs)"),
        (
            "inout-element",
            "proc p(inout x: C?) { x = none }",
            "p(&rs[1])",
        ),
    ] {
        let source = game("RefArraysRefused", top, &format!("{local}  {body}\n{KILL}"));
        match run(&format!("ref-array-{case}"), &source, TEN) {
            Outcome::Unlowered(_) | Outcome::Skipped => {}
            other => panic!("{case}: {other:?}"),
        }
    }
}

/// Forwarding once rewrote a stored reference's two-byte address to a
/// temporary a byte off the one it was copied to, and the low byte landed
/// in both.
#[test]
fn a_reference_bound_through_a_local_agrees() {
    agrees(
        "ref-array-bound",
        "",
        &format!(
            r"  var r: C? = ps[1]
  if let c = r {{ c.hp +%= 3 }}
  yield
  if let c = ps[1] {{ out = c.hp as u16 }}
{KILL}"
        ),
    );
}
