//! Ben's ruling of 2026-11-13 (design part 03 ▸ Numbers): a `bool` casts
//! straight to `fx` and `px`, `false` to 0 and `true` to 1.0, as it does to
//! an integer. A trace holds a fixed-point value's raw bits, 1.0 as 256.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn records(body: &str) -> Vec<TraceRecord> {
    let src = format!("game T {{ target: dmg, edition: 1 }}\n{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{src}\n{e:?}"))
}

fn last(records: &[TraceRecord], names: &[&str]) -> Vec<i64> {
    let vars = &records.last().expect("a tick").vars;
    names.iter().map(|n| vars[*n]).collect()
}

#[test]
fn a_bool_casts_to_fx_and_px_as_zero_or_one() {
    let r = records(
        "var yes: bool = true
var no: bool = false
var a: fx = 0.5
var b: fx = 0.5
var c: px = 0.5
var d: px = 0.5
var e: px = 0.5
scene S {
  a = yes as fx
  b = no as fx
  c = yes as px
  d = no as px
  e = yes as! px
  loop { yield }
}
start S
",
    );
    assert_eq!(last(&r, &["a", "b", "c", "d", "e"]), [256, 0, 256, 0, 256]);
}

#[test]
fn a_comparison_casts_to_fixed_point_as_zero_or_one() {
    let r = records(
        "var lo: u8 = 2
var hi: u8 = 9
var a: fx = 0.5
var b: fx = 0.5
var c: px = 0.5
var d: px = 0.5
scene S {
  a = (lo < hi) as fx
  b = (hi < lo) as fx
  c = (lo < hi) as px + 2.0
  d = (hi < lo) as px
  loop { yield }
}
start S
",
    );
    assert_eq!(last(&r, &["a", "b", "c", "d"]), [256, 0, 3 << 8, 0]);
}
