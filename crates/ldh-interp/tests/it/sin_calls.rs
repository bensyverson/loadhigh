//! `sin(a: u8) -> fx` and `cos` at run time (04 ▸ 6): the byte angle is
//! the index of the one `SIN` table in ldh-tables, so `sin(64)` is 1.0
//! (256 raw), `cos(a)` is `sin(a + 64)` and an angle past 255 wraps by its
//! type. Found by fixtures/parse/s4/raster.ldh, whose std.bands tables call `sin`.

use ldh_tables::SIN;

use crate::support::{input, parse_clean, run};

#[test]
fn sin_and_cos_read_the_sin_table_at_run_time() {
    let src = "game G { target: dmg, edition: 1 }
var a: fx = 0
var b: fx = 0
var c: fx = 0
var d: fx = 0
var e: fx = 0
var w: i8 = 0
var angle: u8 = 37
fn wave(i: u16, amp: i8) -> i8 {
  return floor((amp as fx) * sin((i << 3) as! u8)) as i8
}
scene S {
  a = sin(64)
  b = sin(angle)
  c = cos(angle)
  d = sin(200)
  e = cos(255)
  w = wave(5, 2)
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(2, &[])).unwrap();
    let v = &rs.last().unwrap().vars;
    let raw = |angle: u8| SIN.at(angle).raw();
    assert_eq!(v["a"], 256);
    assert_eq!(v["b"], raw(37));
    assert_eq!(v["c"], raw(37 + 64));
    assert_eq!(v["d"], raw(200));
    assert_eq!(v["e"], raw(255u8.wrapping_add(64)));
    // floor(2 * sin(40)): 2 * 164/256 * ... from the table, floored.
    let want = (2 * raw(40)).div_euclid(256);
    assert_eq!(v["w"], want);
}
