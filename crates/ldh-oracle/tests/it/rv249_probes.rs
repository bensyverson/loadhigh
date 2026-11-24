//! Review rv249's probes of afc00349 (a routine's texts staged above its
//! callers' values). Names carry the `rv249-` prefix.

use crate::text_waits::box_series;

/// A `fn` returning a text it built, called inside another call's
/// argument list, both before and after a staged sibling argument; each
/// routine is over 16 ops so ldh-opt keeps it a routine.
const FN_IN_ARGS: &str = r#"game Rv249A { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
var note: text = ""
var mid: text = ""
var last: text = ""
fn mk(t: text, d: u8) -> text {
  let a = (d * 3 + 1) % 7
  let b = (a * 5 + d) % 9
  let c = (b + d * 2) % 11
  let e = (c * 7 + 3) % 13
  let f = (e * 3 + a) % 17
  return "M{f} {t}"
}
proc pair(a: text, b: text, d: u8) {
  note = "P {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  mid = a
  last = b
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    pair("A {d}", mk("K {d}", d), d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    pair(mk("J {d}", d), "B {d}", d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv249_a_fn_returning_text_inside_an_argument_list() {
    let parses = vec![ldh_syntax::check("p.ldh", FN_IN_ARGS)];
    let lir = ldh_lower::lower(&ldh_check::check(&parses)).unwrap_or_else(|e| panic!("{e}"));
    let lir = crate::built_roms::optimized(lir);
    assert_eq!(lir.routines.len(), 2, "mk and pair stay routines");
    let at: Vec<u32> = (1..=16).map(|k| k * 21).collect();
    let d = box_series("rv249-fn-args", FN_IN_ARGS, &[], &at, 14).expect("gbcli");
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// A diamond: the trail calls `a1` and `c3`; `a1` forwards its
/// parameter to `b2` and to `c3`; `b2` calls `c3` with its own staged
/// text and the forwarded one. Each reads its parameters after staging.
const DIAMOND: &str = r#"game Rv249B { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
var note: text = ""
var mid: text = ""
var last: text = ""
var tail: text = ""
proc c3(x: text, y: text, d: u8) {
  note = "C {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  mid = x
  last = y
}
proc b2(t: text, d: u8) {
  note = "B {d}"
  c3("Y {d}", t, d)
  note = "E {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  tail = t
}
proc a1(t: text, d: u8) {
  note = "A {d}"
  b2(t, d)
  race_free_pad(d)
  c3(t, "Z {d}", d)
  tail = t
}
proc race_free_pad(d: u8) {
  note = "F {d} {d} {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  k = (k * 3 + 5) % 15
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    a1("T {d}", d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    race { await say tail } with { wait 20 }
    c3("Q {d}", "R {d}", d)
    race { await say mid } with { wait 20 }
    race { await say last } with { wait 20 }
    n += 1
  }
}
start S
"#;

#[test]
fn rv249_a_diamond_of_routines_forwarding_a_text() {
    let at: Vec<u32> = (1..=20).map(|k| k * 21).collect();
    let d = box_series("rv249-diamond", DIAMOND, &[], &at, 14).expect("gbcli");
    assert!(d.is_empty(), "{}", d.join("\n"));
}
