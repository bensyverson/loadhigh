//! `==` and `!=` on records compare field by field (03 ▸ Records), and a
//! chain's none against a present record or asset handle is unequal
//! (the optional-chaining design ▸ P8). The first two tests are review
//! rv97's probes, copied as they were written.

use crate::support::{input, parse_clean, run};

/// `==` on a chain of a record field: two nones are equal, none differs
/// from a present record, a present record equals itself (P8).
#[test]
fn a_chained_record_compares_by_presence_then_value() {
    let src = "game T { target: dmg, edition: 1 }
record R { a: u8 = 1 }
actor K 8x8 {
  r: R = R()
  loop { yield }
}
pool ks: K[2]
var b: bool = false
var c: bool = false
var d: bool = false
scene S {
  spawn K in ks
  yield
  b = ks[1]?.r == ks[1]?.r
  c = ks[0]?.r == ks[1]?.r
  d = ks[0]?.r == ks[0]?.r
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(3, &[])).map(|r| r.last().cloned().expect("a record"));
    let got = r
        .map(|r| (r.vars["b"], r.vars["c"], r.vars["d"]))
        .map_err(|e| format!("{e:?}"));
    assert_eq!(got, Ok((1, 0, 1)));
}

/// The same without a chain: is record `==` run at all? (Tells whether
/// the chained case's stop is new.)
#[test]
fn a_plain_record_equality_runs() {
    let src = "game T { target: dmg, edition: 1 }
record R { a: u8 = 1 }
var p: R = R()
var q: R = R()
var b: bool = false
scene S {
  b = p == q
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(2, &[])).map(|r| r.last().cloned().expect("a record"));
    let got = r.map(|r| r.vars["b"]).map_err(|e| format!("{e:?}"));
    assert_eq!(got, Ok(1));
}

/// Every field takes part, a nested record's and an array's elements
/// included, and `!=` is the negation.
#[test]
fn records_differ_by_any_field_nested_or_in_an_array() {
    let src = "game T { target: dmg, edition: 1 }
record In { xs: u8[2], p: v2 }
record R { a: u8, i: In }
var p: R = R(a: 1, i: In(xs: [1, 2], p: (3, 4)))
var q: R = R(a: 1, i: In(xs: [1, 2], p: (3, 4)))
var same: bool = false
var elem: bool = true
var vec: bool = true
var ne: bool = false
scene S {
  same = p == q
  q.i.xs[1] = 9
  elem = p == q
  ne = p != q
  q.i.xs[1] = 2
  q.i.p.y = 5
  vec = p == q
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    let v = &r.last().expect("a record").vars;
    assert_eq!(
        [v["same"], v["elem"], v["ne"], v["vec"]],
        [1, 0, 1, 0],
        "{v:?}"
    );
}

/// A chain's none against a present asset handle is unequal, as against
/// a number (P8).
#[test]
fn a_chained_asset_handle_compares_by_presence_then_value() {
    let src = "game T { target: dmg, edition: 1 }
tiles ts (empty, wall)
actor K 8x8 {
  t: tiles = ts
  loop { yield }
}
pool ks: K[2]
var b: bool = false
var c: bool = true
scene S {
  spawn K in ks
  yield
  b = ks[0]?.t == ks[0]?.t
  c = ks[0]?.t == ks[1]?.t
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(3, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    let v = &r.last().expect("a record").vars;
    assert_eq!([v["b"], v["c"]], [1, 0], "{v:?}");
}

/// Two arrays of one type compare element by element (rulings ▸
/// Eighty-eighth round 16, question 547): equal arrays, arrays that differ
/// in one element, nested arrays and arrays of records, and a chain's
/// array, none against a present one.
#[test]
fn two_arrays_compare_element_by_element() {
    let src = "game T { target: dmg, edition: 1 }
record C { x: u8 = 1 }
actor K 8x8 {
  xs: u8[2] = [1, 2]
  loop { yield }
}
pool ks: K[2]
var p: u8[2] = [1, 2]
var q: u8[2] = [1, 3]
var m: u8[2][2] = [[1, 2], [3, 4]]
var cs: C[2] = [C(), C()]
var a: bool = false
var b: bool = true
var c: bool = false
var d: bool = false
var e: bool = false
var f: bool = true
scene S {
  spawn K in ks
  yield
  a = p == [1, 2]
  b = p == q
  c = p != q
  d = m == [[1, 2], [3, 4]] && cs == [C(), C()]
  e = ks[0]?.xs == ks[0]?.xs
  f = ks[0]?.xs == ks[1]?.xs
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    let r = run(&files, &input(3, &[])).map(|r| r.last().cloned().expect("a record"));
    let got = r
        .map(|r| ["a", "b", "c", "d", "e", "f"].map(|k| r.vars[k]))
        .map_err(|e| format!("{e:?}"));
    assert_eq!(got, Ok([1, 0, 1, 1, 1, 0]));
}
