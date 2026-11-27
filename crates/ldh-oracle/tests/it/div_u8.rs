//! Leaf nWdjSb: a byte `/` or `%` by a value that is not a constant power
//! of two is `DivU8` on the ROM (ldh-gb div.asm), eight steps where a
//! word's `DivU16` takes sixteen (577 M-cycles of a tick of the music
//! app's wave track). Wider and signed divisions keep their routines. The
//! ROM agrees with the interpreter on every pair of a table of edge
//! values, quotient and remainder, plain and compound.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

fn source(ty: &str, name: &str) -> String {
    format!(
        r"game {name} {{ target: dmg, edition: 1 }}
var a: {ty} = 200
var b: {ty} = 7
var q: {ty} = 0
var r: {ty} = 0
var c: {ty} = 0
var m: {ty} = 0
scene S {{
  every frame {{
    q = a / b
    r = a % b
    c = a
    c /= b
    m = a
    m %= b
  }}
  loop {{ yield }}
}}
start S
"
    )
}

#[test]
fn a_byte_division_calls_the_byte_routine_and_a_word_one_the_word_routine() {
    // The script's own code: the routines embedded before it call each other.
    let code = |name: &str, ty: &str| {
        let asm = lowered(name, &source(ty, name)).expect("emits").1;
        asm[asm.find("\nS0_B0:").expect("the script")..].to_owned()
    };
    let byte = code("DivU8Asm", "u8");
    assert!(byte.contains("\tcall DivU8\n"), "no DivU8 call");
    assert!(
        !byte.contains("\tcall DivU16\n"),
        "a byte division calls DivU16"
    );
    let word = code("DivU16Asm", "u16");
    assert!(
        word.contains("\tcall DivU16\n"),
        "a word division calls DivU16"
    );
    assert!(
        !word.contains("\tcall DivU8\n"),
        "a word division calls DivU8"
    );
}

/// Every pair of a table of edge values, 0 as a dividend and never as a
/// divisor (the interpreter stops on it), stepped a tick a pair.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_byte_division_agrees_with_the_interpreter_on_every_pair() {
    let vals = [
        0u32, 1, 2, 3, 5, 7, 10, 15, 16, 17, 100, 127, 128, 129, 200, 254, 255,
    ];
    let table = vals
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let n = vals.len();
    let src = format!(
        r"game DivU8Pairs {{ target: dmg, edition: 1 }}
let VALS: u8[{n}] = [{table}]
var i: u8 = 0
var j: u8 = 1
var q: u8 = 0
var r: u8 = 0
var c: u8 = 0
var m: u8 = 0
var s: u8 = 0
scene S {{
  every frame {{
    let x = VALS[i]
    let y = VALS[j]
    q = x / y
    r = x % y
    c = x
    c /= y
    m = x
    m %= y
    s = s +% (q ^ r)
    j += 1
    if j >= {n} {{
      j = 1
      i = (i + 1) % {n}
    }}
  }}
  loop {{ yield }}
}}
start S
"
    );
    must_agree("divu8-pairs", &src, &ticks(300));
}
