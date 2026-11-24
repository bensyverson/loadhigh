//! Leaf WDy6qg: `rand(lo, hi)` with bounds computed at run time (04 §6
//! ▸ rand; ldh-tables rand.rs ▸ RandStream::rand, which both executors
//! follow): one xorshift step, then `lo` + the step mod (`hi` − `lo` + 1)
//! taken as a `u16`, so `lo == hi` gives `lo`, the whole byte range wraps
//! the count to 256, and a reversed range takes the 16-bit modulus the
//! interpreter does. Names carry the `rs-` prefix: must_agree's work
//! folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// The bounds walk every pair a few ticks give: equal, the whole range,
/// a range of one, reversed by one (the modulus 0, the whole step) and
/// reversed by more, in `u8`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rand_with_computed_u8_bounds_agrees() {
    must_agree(
        "rs-u8",
        r"game RsU8 { target: dmg, edition: 1 }
var lo: u8 = 0
var hi: u8 = 0
var r: u8 = 0
var sum: u16 = 0
scene S {
  every frame {
    r = rand(lo, hi)
    sum = sum *% 3 +% r as u16
    lo +%= 37
    hi +%= 91
  }
  loop { yield }
}
start S
",
        &ticks(90),
    );
}

/// The edges named once each, beside a walk: `lo == hi`, 0 to 255, a
/// reversed pair by one and by 255.
#[test]
fn rand_at_the_edges_of_its_computed_range_agrees() {
    must_agree(
        "rs-edges",
        r"game RsEdges { target: dmg, edition: 1 }
var a: u8 = 7
var z: u8 = 0
var f: u8 = 255
var b: u8 = 6
var c: u8 = 1
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
var r4: u8 = 0
var r5: u8 = 0
scene S {
  every frame {
    r1 = rand(a, a)
    r2 = rand(z, f)
    r3 = rand(a, b)
    r4 = rand(f, z)
    r5 = rand(c, f)
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// Signed bounds compare as signed: -3 to 2 is a range of six, 2 to -3
/// reversed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rand_with_computed_i8_bounds_agrees() {
    must_agree(
        "rs-i8",
        r"game RsI8 { target: dmg, edition: 1 }
var lo: i8 = -3
var hi: i8 = 2
var r: i8 = 0
var q: i8 = 0
var w: i8 = 0
scene S {
  every frame {
    r = rand(lo, hi)
    q = rand(hi, lo)
    w = rand(lo, lo +% 100)
    lo +%= 13
  }
  loop { yield }
}
start S
",
        &ticks(60),
    );
}

/// A named stream with computed bounds advances that stream alone, in
/// order with the default one; the RPG's own form, `rand(0, atk / 4)`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rand_of_a_stream_with_computed_bounds_agrees() {
    must_agree(
        "rs-stream",
        r"game RsStream { target: dmg, edition: 1 }
rng bag seeded 777
var atk: u8 = 0
var r: u8 = 0
var s: u8 = 0
scene S {
  every frame {
    r = rand(0, atk / 4)
    s = bag.rand(atk, 200)
    atk +%= 29
  }
  loop { yield }
}
start S
",
        &ticks(50),
    );
}

/// A program whose every `rand` has constant bounds a byte's count takes
/// embeds no span routine, so its ROM is the one it was before.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_constant_bounds_embed_no_span_routine() {
    let source = r"game RsConst { target: dmg, edition: 1 }
var r: u8 = 0
scene S {
  every frame { r = rand(1, 6) }
  loop { yield }
}
start S
";
    let (_, asm) = crate::built_roms::lowered("rs-const.ldh", source).expect("emits");
    assert!(asm.contains("call Range"), "the constant row is gone");
    assert!(!asm.contains("RandSpan"), "a span routine is embedded");
}
