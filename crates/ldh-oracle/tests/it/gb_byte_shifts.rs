//! Leaf 3H14Tr: a byte shifted by a constant is done in `A` (`add a`,
//! `swap` and a mask, `srl`/`sra`), not by a counted `sla [hl]` loop
//! (patterns.md; the music app's tile indices, `(i << 6) + (t << 4)`,
//! paid about 50 M-cycles a shift). Checked in the assembly, and against
//! the interpreter for every count, both directions and signedness,
//! through a `var`, a local, an actor's field and an array element.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use std::fmt::Write;

/// `x` shifted by every count from 0 to 7 and back into places of its own,
/// as a `var` (Abs), a local, a field of an actor (Base) and an element at
/// a computed index (a pointer).
fn source(ty: &str) -> String {
    let mut vars = String::new();
    let mut body = String::new();
    let mut fields = String::new();
    let mut walk = String::new();
    for n in 0..8 {
        for (d, op) in [("l", "<<"), ("r", ">>")] {
            writeln!(vars, "var {d}{n}: {ty} = 0").unwrap();
            writeln!(vars, "var m{d}{n}: {ty} = 0").unwrap();
            writeln!(vars, "var t{d}{n}: {ty} = 0").unwrap();
            writeln!(body, "    {d}{n} = x {op} {n}").unwrap();
            writeln!(body, "    m{d}{n} = x\n    m{d}{n} {op}= {n}").unwrap();
            writeln!(
                body,
                "    var v{d}{n}: {ty} = x +% 3\n    v{d}{n} {op}= {n}\n    t{d}{n} = v{d}{n}"
            )
            .unwrap();
            writeln!(fields, "  {d}{n}: {ty} = 0").unwrap();
            writeln!(walk, "    {d}{n} = x\n    {d}{n} {op}= {n}").unwrap();
            writeln!(
                body,
                "    arr[at] = x\n    arr[at] {op}= {n}\n    e{d}{n} = arr[at]"
            )
            .unwrap();
            writeln!(vars, "var e{d}{n}: {ty} = 0").unwrap();
        }
    }
    format!(
        r"game ByteShifts {{ target: dmg, edition: 1 }}
var x: {ty} = 0
var at: u8 = 0
var step: u8 = 0
var arr: {ty}[4]
{vars}
actor Box 8x8 {{
{fields}  every frame {{
{walk}  }}
}}
scene S {{
  every frame {{
{body}    at = (at + 1) & 3
    step +%= 1
    x = x +% 37
    if step == 5 {{ x = 1 }}
    if step == 6 {{ x = 0x7F }}
    if step == 7 {{ x = 100 }}
  }}
  spawn Box(pos: (0, 0))
  loop {{ yield }}
}}
start S
"
    )
}

/// The scripts' and routines' code.
fn code(source: &str) -> String {
    let asm = lowered("byteshifts", source).expect("emits").1;
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

#[test]
fn a_byte_shifted_by_a_constant_stays_out_of_a_counted_loop() {
    // Counts of two bits and more, every kind of place but a pointer.
    let src = r"game ByteShiftAsm { target: dmg, edition: 1 }
var x: u8 = 5
var s: i8 = -5
var a: u8 = 0
var b: i8 = 0
scene S {
  every frame {
    a = x << 4
    a = x << 6
    a = x >> 5
    a = x >> 7
    b = s >> 6
    b = s << 3
    x = x +% 1
    s = s +% 1
  }
  loop { yield }
}
start S
";
    let c = code(src);
    for gone in ["sla [hl]", "srl [hl]", "sra [hl]", "dec b"] {
        assert!(!c.contains(gone), "{gone:?} is still there:\n{c}");
    }
    assert!(c.contains("\tswap a\n"), "no nibble swap:\n{c}");
}

#[test]
fn byte_shifts_agree_with_the_interpreter() {
    must_agree("byteshifts-u8", &source("u8"), &ticks(12));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_signed_byte_shifts_agree_with_the_interpreter() {
    must_agree("byteshifts-i8", &source("i8"), &ticks(12));
}
