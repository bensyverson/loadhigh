//! Rulings ▸ Fifty-second round 1: `+%`, `-%`, `*%` and their compound
//! forms compute a wrap meant on purpose. Until the hard line moves the
//! interpreter (and the checker, leaf cl5jx3) to one type per operation,
//! each wraps in the common type ldh-check gives its plain operator today
//! (ldh-tables' root rows), so `u8 +% u8` wraps in `u8` and `u8 -% u8` is
//! an `i16`; a compound form wraps in its place's type.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn records(body: &str) -> Vec<TraceRecord> {
    let src = format!("game T {{ target: dmg, edition: 1 }}\n{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{src}\n{e:?}"))
}

fn last(records: &[TraceRecord], name: &str) -> i64 {
    records.last().expect("a tick").vars[name]
}

#[test]
fn each_wrap_wraps_in_its_operands_common_type() {
    let r = records(
        "var a: u8 = 250
var b: u8 = 10
var s: u8 = 0
var d: i16 = 0
var m: u16 = 0
var n: u8 = 0
scene S {
  s = a +% b
  d = b -% a
  m = a *% b
  n = (a *% b) as! u8
  loop { yield }
}
start S
",
    );
    assert_eq!(
        (last(&r, "s"), last(&r, "d"), last(&r, "m"), last(&r, "n")),
        (4, -240, 2500, 196)
    );
}

#[test]
fn a_wrap_on_two_sixteen_bit_values_wraps_at_sixteen_bits() {
    let r = records(
        "var a: u16 = 65535
var s: u16 = 0
var i: i16 = 32767
var j: i16 = 0
scene S {
  s = a +% 2
  j = i +% 1
  loop { yield }
}
start S
",
    );
    assert_eq!((last(&r, "s"), last(&r, "j")), (1, -32768));
}

#[test]
fn each_compound_wrap_wraps_in_its_place() {
    let r = records(
        "var x: u8 = 250
var y: u8 = 3
var z: u8 = 200
var w: i8 = 127
scene S {
  x +%= 10
  y -%= 5
  z *%= 2
  w +%= 1
  loop { yield }
}
start S
",
    );
    assert_eq!(
        (last(&r, "x"), last(&r, "y"), last(&r, "z"), last(&r, "w")),
        (4, 254, 144, -128)
    );
}

#[test]
fn a_compound_wrap_on_a_literal_only_local_runs() {
    let r = records(
        "var r: u8 = 0
scene S {
  var k = 250
  k +%= 10
  r = k
  loop { yield }
}
start S
",
    );
    assert_eq!(last(&r, "r"), 4);
}
