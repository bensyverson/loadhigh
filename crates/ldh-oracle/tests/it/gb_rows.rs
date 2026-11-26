//! ldh-gb's rows for values wider than a byte on flat operands (constants,
//! absolute places, temporaries; patterns.md Errata 71, leaf 6VaFD7): a
//! sum, difference or bitwise operation as one carry chain with no copy
//! through hWide, a compare of two flat values with both biased high bytes
//! in registers, and shifts unrolled or in registers. Each is built and run
//! against the interpreter with values stepping across the carries, and
//! the platformer's assembly is checked for the shapes.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// The scripts' code of `source`'s assembly, from its first block on.
fn code_of(name: &str, source: &str) -> String {
    let asm = lowered(name, source).expect("emits").1;
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

/// No wide row on flat operands copies through hWide, and no shift of
/// three bits or fewer counts in a loop.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flat_rows_go_through_no_scratch() {
    let code = code_of(
        "gbrows_shape",
        r"game GbRowsShape { target: dmg, edition: 1 }
var a: i16 = -300
var b: u16 = 65000
var c: i16 = 250
var s1: i16 = 0
var s2: u16 = 0
var w: u8 = 0
scene S {
  every frame {
    s1 = (a +% 255) -% c
    s2 = (b & 65280) | 15
    if a <= c { w = 1 } else { w = 2 }
    s1 = s1 >> 3
    a = a +% 97
  }
  loop { yield }
}
start S
",
    );
    assert!(!code.contains("hWide"), "{code}");
    assert!(!code.contains("\tdec b\n"), "{code}");
}

/// Sums, differences and bitwise operations of two and three bytes
/// whose operands are variables, constants and expression temporaries,
/// each stepping across a byte's carry every few ticks; a result stored
/// over one of its own operands; saturating sums at the type's top.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_flat_carry_chains_agree_across_their_carries() {
    must_agree(
        "gbrows-chain",
        r"game GbRowsChain { target: dmg, edition: 1 }
var a: i16 = -300
var b: u16 = 65000
var c: i16 = 250
var p: px = 250
var q: fx = 1.5
var s1: i16 = 0
var s2: u16 = 0
var s3: u16 = 0
var s4: i16 = 0
var s5: px = 0
var s6: u16 = 0
var s7: i16 = 0
var s8: px = 0
var s9: fx = 0
scene S {
  every frame {
    s1 = (a +% 255) -% c
    s2 = (b & 65280) | 15
    s3 = b +| 700
    s4 = (a +% c) +% (c -% a)
    s5 = p + 0.75
    s6 = (b ^ 255) -% (b & 255)
    s7 = a
    s7 = s7 +% c
    s8 = (p - 1.25) + (p + 2)
    s9 = q + q
    b = b +% 211
    a = a +% 97
    c = c -% 3
    p = p + 1.5
    q = q - 0.25
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// Signed and unsigned compares of two variables and of a variable with a
/// temporary, at every operator, across zero and the bytes' carries.
#[test]
fn flat_compares_agree_across_their_carries() {
    must_agree(
        "gbrows-cmp",
        r"game GbRowsCmp { target: dmg, edition: 1 }
var a: i16 = -260
var c: i16 = -250
var u: u16 = 250
var v: u16 = 262
var p: px = -2
var r: px = 2
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: u8 = 0
var w8: u8 = 0
scene S {
  every frame {
    if a <= c { w1 = 1 } else { w1 = 2 }
    if a < c { w2 = 1 } else { w2 = 2 }
    if c >= a { w3 = 1 } else { w3 = 2 }
    if u > v { w4 = 1 } else { w4 = 2 }
    if u <= v +% 1 { w5 = 1 } else { w5 = 2 }
    if (a +% 1) > c { w6 = 1 } else { w6 = 2 }
    if p < r { w7 = 1 } else { w7 = 2 }
    if p + 0.5 >= r { w8 = 1 } else { w8 = 2 }
    a = a +% 1
    u = u +% 1
    p = p + 0.25
  }
  loop { yield }
}
start S
",
        &ticks(24),
    );
}

/// Shifts of one and two bytes, left and right, signed and unsigned, by
/// one to seven bits, of variables and temporaries.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_shifts_agree_at_every_count() {
    must_agree(
        "gbrows-shift",
        r"game GbRowsShift { target: dmg, edition: 1 }
var a: i16 = -1234
var b: u16 = 4660
var k: u8 = 200
var s1: i16 = 0
var s2: i16 = 0
var s3: i16 = 0
var s4: i16 = 0
var s5: u16 = 0
var s6: u16 = 0
var s7: u16 = 0
var s8: i16 = 0
var s9: u8 = 0
var s10: u16 = 0
scene S {
  every frame {
    s1 = a >> 1
    s2 = a >> 3
    s3 = a >> 4
    s4 = a >> 7
    s5 = b << 2
    s6 = b << 5
    s7 = b >> 6
    s8 = (a +% 3) << 4
    s9 = k >> 2
    s10 = (b +% 1) >> 5
    a = a +% 77
    b = b +% 199
    k = k +% 13
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// A pooled kind's fields, reached through its base: a field and a
/// constant into a temporary (the field's bytes stepped by `inc l`), a
/// variable less a field, a field compared with a temporary, each across
/// a carry, in two slots that differ.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_pooled_fields_agree_across_their_carries() {
    must_agree(
        "gbrows-pool",
        r"game GbRowsPool { target: dmg, edition: 1 }
var v: i16 = 300
var w1: i16 = 0
var w2: i16 = 0
var w3: px = 0
var w4: u8 = 0
actor Box 8x8 {
  n: i16 = 250
  x: px = 120.5
  every frame {
    w1 = (n +% 7) >> 1
    w2 = (v -% n) +% 1
    w3 = (x + 0.75) - 1
    if (x - 2) < (n as px) { w4 = 1 } else { w4 = 2 }
    n = n +% 3
    x = x + 0.25
  }
}
pool boxes: Box[2]
scene S {
  spawn Box(n: 240, x: 130.25) in boxes
  spawn Box(n: -5, x: 0.5) in boxes
  loop {
    v = v +% 5
    yield
  }
}
start S
",
        &ticks(24),
    );
}
