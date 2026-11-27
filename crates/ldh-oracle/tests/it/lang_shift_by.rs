//! Leaf dxb8Ne: a shift by a computed count is one `ShiftBy` op on the ROM
//! (ldh-gb arith.rs ▸ shift_by), a bit a pass in the registers for a byte
//! or a word and through memory for a wider value, where the lowering made
//! a loop of blocks with a compare, a one-bit shift and a count's
//! decrement a bit (about 45 M-cycles a bit). The count is held to the
//! width first, so a count at or past it gives 0 for `<<` and the sign for
//! `>>` (04 ▸ 6 ▸ Shifts). Agrees with the interpreter tick by tick for
//! every width, signed and unsigned, both ways.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// A program shifting values of every width by each count of a table
/// (0, 1, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 255) a tick.
fn source(ty: &str, vals: &str) -> String {
    format!(
        r#"game ShiftBy {{ target: dmg, edition: 1 }}
let COUNTS: u8[13] = [0, 1, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 255]
let VALS: {ty}[5] = [{vals}]
var t: u8 = 0
var k: u8 = 0
var x: {ty} = 0
var l: {ty} = 0
var r: {ty} = 0
var c: {ty} = 0
scene S {{
  every frame {{
    k = COUNTS[t % 13]
    x = VALS[t % 5]
    l = x << k
    r = x >> k
    c = x
    c >>= k
    t += 1
  }}
  loop {{ yield }}
}}
start S
"#
    )
}

const U16: &str = "0, 1, 0x8001, 0xFFFF, 0x1234";

#[test]
fn a_word_shifted_by_a_computed_count_runs_in_registers() {
    let asm = lowered("shift-by.ldh", &source("u16", U16))
        .expect("it emits")
        .1;
    let code = &asm[asm.find("\nS0_B0:").expect("the first script")..];
    let code = &code[..code.find("\nSECTION").unwrap_or(code.len())];
    assert!(
        !code.contains("sla [hl]"),
        "a one-bit shift through memory is still in the loop"
    );
    assert!(code.contains("add hl, hl"), "no shift in the registers");
}

#[test]
fn computed_shifts_of_words_agree_with_the_interpreter() {
    must_agree("shift-by-u16", &source("u16", U16), &ticks(27));
}

#[test]
fn computed_shifts_of_signed_words_agree_with_the_interpreter() {
    let src = source("i16", "0, 1, -1, -30000, 0x1234");
    must_agree("shift-by-i16", &src, &ticks(27));
}

#[test]
fn computed_shifts_of_bytes_agree_with_the_interpreter() {
    must_agree(
        "shift-by-u8",
        &source("u8", "0, 1, 0x81, 255, 0x34"),
        &ticks(27),
    );
    must_agree(
        "shift-by-i8",
        &source("i8", "0, 1, -1, -100, 52"),
        &ticks(27),
    );
}

#[test]
fn computed_shifts_of_long_values_agree_with_the_interpreter() {
    must_agree(
        "shift-by-u32",
        &source("u32", "0, 1, 0x80000001, 0xFFFFFFFF, 0x12345678"),
        &ticks(27),
    );
    must_agree(
        "shift-by-i32",
        &source("i32", "0, 1, -1, -2000000000, 0x12345678"),
        &ticks(27),
    );
}
