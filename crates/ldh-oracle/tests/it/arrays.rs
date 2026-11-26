//! Leaf a640Bz (patterns.md Errata 46, 47): what std.sound's `pulse`,
//! `tune` and `stop` need of the backend, in user code: a `var` array of
//! scalars or of an enum read and written at a constant index and at a
//! computed one, a constant table (`let` of an array) read at a computed
//! index, `-|` of one and two bytes, and `*` of two bytes. Built through
//! gbcli and compared with the interpreter; the arrays themselves are not
//! traced, so each tick copies what it read into scalar `var`s.

use crate::rv114_probes::{must_agree, ticks};

const ARRAYS: &str = r"game Arrays { target: dmg, edition: 1 }
enum Mark { idle, tune, strike, stop }
let LOW: u8[3] = [3, 7, 12]
let TABLE: u16[6] = [44, 157, 263, 1046, 2001, 2017]
var image: u8[8]
var marks: Mark[4]
var i: u8 = 0
var got: u8 = 0
var low: u8 = 0
var period: u16 = 0
var mark: u8 = 0
var sat: u8 = 0
var up: u8 = 0
var wide: u16 = 0
var prod: u16 = 0
scene S {
  every frame {
    let k = i % 8
    image[k] = i + 1
    image[2] = image[2] + 3
    got = image[(i + 7) % 8]
    low = LOW[i % 3] + image[2]
    period = TABLE[i % 6]
    marks[i % 4] = .strike
    if marks[(i + 1) % 4] == .strike { marks[(i + 1) % 4] = .stop }
    mark = marks[(i + 2) % 4] as u8
    sat = (i * 3) -| 40
    up = (i * 3) +| 100
    wide = period -| 1000
    prod = (period & 255) * ((i as u16) + 1)
    i +%= 1
  }
  loop { yield }
}
start S
";

/// Sixty ticks: every element written and read back several times, the
/// table's every entry read, and both saturating subtractions on both
/// sides of zero.
#[test]
fn arrays_tables_and_wide_products_agree_with_the_interpreter() {
    must_agree("arrays", ARRAYS, &ticks(60));
}

/// `+|` and `-|` saturate an unsigned value at its bounds; a signed one
/// saturates at its own, which ldh-gb has no row for, so it is refused
/// by name rather than built wrong.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_signed_saturating_sum_has_no_row() {
    let src = r"game Signed { target: dmg, edition: 1 }
var s: i8 = 0
scene S {
  every frame { s = s -| 1 }
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check("signed.ldh", src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap();
    let e = ldh_gb::emit(&lir).unwrap_err().to_string();
    assert!(e.contains("a signed SatSub"), "{e}");
}
