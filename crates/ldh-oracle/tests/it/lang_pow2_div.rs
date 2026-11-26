//! Leaf lower109: an unsigned `/` or `%` by a constant power of two is a
//! right shift or a mask on the ROM (ldh-lower expr.rs ▸ pow2_division),
//! and agrees with the interpreter tick by tick. Each program steps a
//! table of edge values (0, 1, max, max - 1 and a middle one) a tick, and
//! divides it by every divisor of its width, plain and compound; a signed
//! type, which keeps its software division, rides along.

use crate::rv114_probes::{must_agree, ticks};

/// A program dividing `ty`'s edge values by each of `divisors`, with
/// `x / d` and `x % d` in expressions, `/=` and `%=` forms, a routine's
/// parameter and local, and an actor-less scene field; `max` is the type's
/// largest value.
fn source(name: &str, ty: &str, max: u64, divisors: &[u64]) -> String {
    let vals = [0, 1, 2, 7, 8, 9, max / 2 + 1, max - 1, max];
    let table = vals
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let n = vals.len();
    let mut vars = String::new();
    let mut body = String::new();
    for d in divisors {
        vars += &format!(
            "var q{d}: {ty} = 0\nvar r{d}: {ty} = 0\nvar c{d}: {ty} = 0\nvar m{d}: {ty} = 0\n"
        );
        body += &format!(
            "    q{d} = x / {d}\n    r{d} = x % {d}\n    c{d} = x\n    c{d} /= {d}\n    m{d} = x\n    m{d} %= {d}\n    q{d} = q{d} / 2 + via(x) / {d}\n"
        );
    }
    format!(
        r#"game {name} {{ target: dmg, edition: 1 }}
let VALS: {ty}[{n}] = [{table}]
var t: u8 = 0
var x: {ty} = 0
{vars}fn via(v: {ty}) -> {ty} {{
  let w = v
  return (w % 16) / 2 + v / 4
}}
scene S {{
  every frame {{
    x = VALS[t % {n}]
{body}    t += 1
  }}
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
fn unsigned_byte_pow2_division_agrees_with_the_interpreter() {
    let src = source("Pow2U8", "u8", 255, &[1, 2, 4, 8, 128]);
    must_agree("pow2-u8", &src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_unsigned_word_pow2_division_agrees_with_the_interpreter() {
    let src = source("Pow2U16", "u16", 65535, &[1, 2, 4, 8, 128, 256, 32768]);
    must_agree("pow2-u16", &src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_unsigned_long_pow2_division_agrees_with_the_interpreter() {
    let src = source(
        "Pow2U32",
        "u32",
        u64::from(u32::MAX),
        &[1, 2, 4, 8, 128, 256, 32768, 65536, 2_147_483_648],
    );
    must_agree("pow2-u32", &src, &ticks(10));
}

/// Signed values keep the software division, so `-7 / 4` is still -1 and
/// `-7 % 4` is -3 on both sides.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_signed_division_by_a_power_of_two_still_truncates_toward_zero() {
    let src = r#"game Pow2Signed { target: dmg, edition: 1 }
let VALS: i16[8] = [0, 1, -1, -7, 7, -32768, 32767, -129]
var t: u8 = 0
var x: i16 = 0
var q: i16 = 0
var r: i16 = 0
var b: i8 = 0
var bq: i8 = 0
var br: i8 = 0
scene S {
  every frame {
    x = VALS[t % 8]
    q = x / 4
    r = x % 4
    b = (x % 100) as i8
    bq = b / 8
    br = b % 8
    t += 1
  }
  loop { yield }
}
start S
"#;
    must_agree("pow2-signed", src, &ticks(10));
}
