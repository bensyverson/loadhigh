//! Leaf dxb8Ne: a `*` of one or two integer bytes by a constant is inline
//! shift-and-add in registers on the ROM (ldh-gb arith.rs ▸ scale), not
//! mul.asm's 16-step `MulU16` call (about 250 M-cycles), and agrees with
//! the interpreter tick by tick. Each program steps a table of edge
//! values a tick and multiplies it by every factor, either side, plain
//! and compound, as the wrapping `*%` (a plain `*` the interpreter stops
//! on is left out of the table).

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// A program multiplying `ty`'s `vals` by each of `factors`, wrapping,
/// with the factor on either side, in place, through a routine's
/// parameter, and in a computed array index.
fn source(name: &str, ty: &str, vals: &[i64], factors: &[i64]) -> String {
    let table = vals
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let n = vals.len();
    let mut vars = String::new();
    let mut body = String::new();
    for k in factors {
        let id = format!("p{k}");
        vars += &format!("var r{id}: {ty} = 0\nvar l{id}: {ty} = 0\nvar c{id}: {ty} = 0\n");
        body += &format!(
            "    r{id} = x *% {k}\n    l{id} = {k} *% x\n    c{id} = x\n    c{id} *%= {k}\n    r{id} = r{id} *% 1 +% via(x) *% {k}\n"
        );
    }
    format!(
        r#"game {name} {{ target: dmg, edition: 1 }}
let VALS: {ty}[{n}] = [{table}]
var t: u8 = 0
var x: {ty} = 0
{vars}fn via(v: {ty}) -> {ty} {{
  let w = v
  return w *% 3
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

/// A `u8` program: its factors are bytes.
fn byte_source() -> String {
    source(
        "ConstMulU8",
        "u8",
        &[0, 1, 2, 3, 7, 16, 100, 127, 128, 200, 254, 255],
        &[0, 1, 2, 3, 5, 6, 7, 10, 35, 100, 141, 255],
    )
}

/// The ROM's code for `byte_source`, the first script on.
fn code_of(src: &str) -> String {
    let asm = lowered("const-mul.ldh", src).expect("it emits").1;
    asm[asm.find("\nS0_B0:").expect("the first script")..].to_string()
}

#[test]
fn a_product_by_a_constant_calls_no_multiplication_routine() {
    let code = code_of(&byte_source());
    assert!(
        !code.contains("call MulU16"),
        "a constant factor still calls MulU16"
    );
    // The same product by a variable still does: the shortcut is the
    // constant's alone.
    let src = r#"game VarMul { target: dmg, edition: 1 }
var a: u16 = 300
var b: u16 = 7
var c: u16 = 0
scene S {
  every frame { c = a *% b }
  loop { yield }
}
start S
"#;
    assert!(code_of(src).contains("call MulU16"));
}

#[test]
fn a_word_product_by_a_constant_calls_no_multiplication_routine() {
    let src = source(
        "ConstMulWord",
        "u16",
        &[0, 1, 2, 255, 256, 65535],
        &[3, 35, 141, 1000],
    );
    assert!(!code_of(&src).contains("call MulU16"));
}

#[test]
fn byte_products_by_constants_agree_with_the_interpreter() {
    must_agree("const-mul-u8", &byte_source(), &ticks(14));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_word_products_by_constants_agree_with_the_interpreter() {
    let src = source(
        "ConstMulU16",
        "u16",
        &[0, 1, 2, 3, 255, 256, 257, 1000, 12345, 32768, 65534, 65535],
        &[
            0, 1, 2, 3, 5, 6, 7, 10, 35, 141, 255, 256, 257, 1000, 4660, 65535,
        ],
    );
    must_agree("const-mul-u16", &src, &ticks(14));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_signed_products_by_constants_agree_with_the_interpreter() {
    let word = source(
        "ConstMulI16",
        "i16",
        &[0, 1, -1, 2, -2, 127, -128, 255, 1000, -1000, 32767, -32768],
        &[0, 1, 2, 3, 5, 7, 35, 141, 255, 256, 1000, 32767],
    );
    must_agree("const-mul-i16", &word, &ticks(14));
    let byte = source(
        "ConstMulI8",
        "i8",
        &[0, 1, -1, 2, -2, 63, -64, 127, -128],
        &[0, 1, 2, 3, 5, 7, 35, 100, 127],
    );
    must_agree("const-mul-i8", &byte, &ticks(11));
}

/// The lines of the first script's code reading `bigs[i & 3].b` of a
/// 35-byte record: the element's offset is the index times 35.
fn index_lines() -> usize {
    let src = r#"game BigIndex { target: dmg, edition: 1 }
record Big { pad: u8[34], b: u8 = 0 }
var bigs: Big[4]
var i: u8 = 0
var y: u8 = 0
scene S {
  every frame {
    y = bigs[i & 3].b
    i += 1
  }
  loop { yield }
}
start S
"#;
    let code = code_of(src);
    code.lines()
        .take_while(|l| !l.starts_with("SECTION"))
        .count()
}

#[test]
fn an_index_into_an_array_of_records_scales_by_the_constant_inline() {
    // Shift-and-add through memory temporaries took 90 lines; the
    // product in the registers takes about 48.
    let n = index_lines();
    assert!(n < 60, "{n} lines for one indexed read");
}

#[test]
fn indexed_reads_of_a_35_byte_record_agree_with_the_interpreter() {
    let src = r#"game BigIndexAgree { target: dmg, edition: 1 }
record Big { pad: u8[34], b: u8 = 0 }
var bigs: Big[4]
var i: u8 = 0
var y: u8 = 0
var z: u8 = 0
scene S {
  every frame {
    bigs[i & 3].b = i + 5
    bigs[(i + 1) & 3].pad[i & 31] = i
    y = bigs[(i + 2) & 3].b
    z = bigs[i & 3].pad[(i + 3) & 31] + bigs[(i + 3) & 3].b
    i += 1
  }
  loop { yield }
}
start S
"#;
    must_agree("big-index", src, &ticks(14));
}
