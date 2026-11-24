//! Review rv132's probes of the inline sfx tones on the built ROM (commit
//! d029edfa) and the backend's arrays, `*` and `+|`/`-|` that std.sound
//! brought: small programs lowered, emitted, built through gbcli and
//! compared with the interpreter, sound image included where the program
//! reaches std.sound. Each asserts what the language requires (agree, or
//! be refused by name), so a red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// An array of `u32` read and written at a computed index.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv132_u32_array_at_a_computed_index() {
    agrees_or_is_refused(
        "rv132u32",
        r"game U32 { target: dmg, edition: 1 }
var big: u32[4]
var i: u8 = 0
var got: u32 = 0
scene S {
  every frame {
    let k = i % 4
    big[k] = (i as u32) + 70000
    got = big[(i + 3) % 4]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(20),
        "array",
    );
}

/// A `u8` array's element read into a `u16` place, and a `u8` value
/// stored into a `u16` array's element: the element's width is the
/// array's, not the other operand's.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_widening_through_an_array_element() {
    agrees_or_is_refused(
        "rv132widen",
        r"game Widen { target: dmg, edition: 1 }
let SMALL: u8[4] = [10, 20, 30, 40]
var small: u8[4]
var wide: u16[4]
var i: u8 = 0
var w: u16 = 0
var v: u16 = 0
var x: u16 = 0
var y: u16 = 0
scene S {
  every frame {
    let k = i % 4
    small[k] = i + 1
    w = small[(i + 1) % 4]
    v = SMALL[k]
    wide[k] = i
    x = wide[(i + 2) % 4]
    y = wide[0] + wide[1] + wide[2] + wide[3]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(20),
        "widen",
    );
}

/// Compound assignment at a computed index, and an index that is itself
/// an element.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_compound_and_nested_indexes() {
    agrees_or_is_refused(
        "rv132compound",
        r"game Compound { target: dmg, edition: 1 }
var a: u8[4]
var b: u8[4] = [3, 2, 1, 0]
var i: u8 = 0
var s0: u8 = 0
var s1: u8 = 0
var s2: u8 = 0
var s3: u8 = 0
scene S {
  every frame {
    let k = i % 4
    a[k] += 1
    a[b[k]] +%= 2
    a[k] = a[b[k]]
    s0 = a[0]
    s1 = a[1]
    s2 = a[2]
    s3 = a[3]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(30),
        "index",
    );
}

/// An array of records at a computed index: a field read and written.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_records_at_a_computed_index() {
    agrees_or_is_refused(
        "rv132records",
        r"game Records { target: dmg, edition: 1 }
record P { x: u8, y: u16 }
var ps: P[4]
var i: u8 = 0
var gx: u8 = 0
var gy: u16 = 0
scene S {
  every frame {
    let k = i % 4
    ps[k].x = i
    ps[k].y = (i as u16) + 300
    gx = ps[(i + 3) % 4].x
    gy = ps[(i + 3) % 4].y
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(20),
        "of this type",
    );
}

/// Signed elements, `i16` and `i8`, negative values read back.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_signed_arrays() {
    agrees_or_is_refused(
        "rv132signed",
        r"game Signed { target: dmg, edition: 1 }
let T: i16[4] = [-300, -1, 0, 300]
var a: i8[4]
var i: u8 = 0
var t: i16 = 0
var g: i8 = 0
scene S {
  every frame {
    let k = i % 4
    t = T[k]
    a[k] = -5
    g = a[(i + 4) % 4]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
        "index",
    );
}

/// Two-byte products near the wrap, and `+|`/`-|` at both bounds of a
/// `u8` and a `u16`.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_products_and_saturation_at_the_bounds() {
    must_agree(
        "rv132bounds",
        r"game Bounds { target: dmg, edition: 1 }
var i: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u16 = 0
var d: u16 = 0
var e: u16 = 0
var f: u8 = 0
scene S {
  every frame {
    a = (250 as u8) +| i
    b = i -| 5
    c = (65530 as u16) +| (i as u16)
    d = (i as u16) -| 3
    e = ((i as u16) + 200) * ((i as u16) + 100)
    f = (i % 16) * (i % 16)
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

const TONES: &str = r"game Tones { target: dmg, edition: 1 }
sfx up: tone C2 to C8 for 6
sfx down: tone C8 to C2 for 5
sfx one: tone As4 for 1
sfx flat: tone G3 to Gs3 for 255
var t: u16 = 0
scene S {
  every frame {
    t += 1
    if t == 2 { play up }
    if t == 4 { play down }
    if t == 4 { play one }
    if t == 12 { play down }
    if t == 13 { play one }
    if t == 20 {
      play up
      play down
    }
    if t >= 30 && t < 40 { play one }
    if t == 45 { play flat }
    if t == 60 { goto T }
  }
  loop { yield }
}
scene T {
  every frame {
    t += 1
    if t == 70 { play down }
    if t == 80 { goto S }
  }
  loop { yield }
}
start S
";

/// Tones up and down the whole range, a one-tick tone, one cut short by
/// another in its first tick and later, two `play`s in one tick, one
/// played every tick, and one sounding across two `goto`s.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_tones_across_the_range_and_scene_changes() {
    must_agree("rv132tones", TONES, &ticks(400));
}

/// Arrays that are not top-level `var`s or `let`s, indexed at a computed
/// index: a scene field's, a kind field's and a local's.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_arrays_outside_the_globals() {
    agrees_or_is_refused(
        "rv132scenearr",
        r"game SceneArr { target: dmg, edition: 1 }
var i: u8 = 0
var g: u8 = 0
scene S {
  xs: u8[4] = [0, 0, 0, 0]
  every frame {
    xs[i % 4] = i
    g = xs[(i + 1) % 4]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
        "array",
    );
    agrees_or_is_refused(
        "rv132localarr",
        r"game LocalArr { target: dmg, edition: 1 }
var i: u8 = 0
var g: u8 = 0
scene S {
  every frame {
    let xs: u8[4] = [9, 8, 7, 6]
    g = xs[i % 4]
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
        // A local array held in temporaries is still refused, now by its
        // own name (arrays.rs; it read "a `let` of this type", then "an
        // index into this array").
        "a computed index into a local",
    );
}

/// Signed products of one and two bytes, negative operands, and a `u32`
/// product, which needs a row or a refusal.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_signed_and_wide_products() {
    must_agree(
        "rv132smul",
        r"game SMul { target: dmg, edition: 1 }
var i: u8 = 0
var a: i8 = 0
var b: i16 = 0
scene S {
  every frame {
    a = ((i % 8) as i8 - 4) * 3
    b = ((i as i16) - 20) * -7
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// A `u32` product: the lowering accepts it and ldh-gb has no row, so
/// the program does not build though the lowering said it would.
#[test]
fn rv132_u32_product_lowers_but_does_not_emit() {
    agrees_or_is_refused(
        "rv132wmul",
        r"game WMul { target: dmg, edition: 1 }
var i: u8 = 0
var w: u32 = 0
scene S {
  every frame {
    w = (i as u32) * 1000
    i +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(10),
        "product",
    );
}

/// A constant table read at a computed index outside a trail's body: a
/// scene field's start value, an actor's spawn, a `fn`, a handler and a
/// `cut`.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_tables_read_from_every_kind_of_code() {
    agrees_or_is_refused(
        "rv132tables",
        r"game Tables { target: dmg, edition: 1 }
let PAD: u8[2] = [1, 2]
let A: u8[4] = [5, 6, 7, 8]
let B: u16[3] = [300, 400, 500]
let C: u8[4] = [9, 10, 11, 12]
var n: u8 = 0
var got: u8 = 0
var wide: u16 = 0
var last: u8 = 0
fn pick(i: u8) -> u8 { return C[i % 4] }
actor Bit 8x8 {
  v: u8 = 1
  every frame {
    last = A[(v + n) % 4]
    kill
  }
}
scene S {
  f: u16 = 0
  on press a { got = A[(n + 1) % 4] }
  every frame {
    n +%= 1
    f = B[n % 3]
    wide = f
    got = pick(n)
    if n % 5 == 0 { spawn Bit() }
    if n == 20 { goto S }
  }
  loop { yield }
}
start S
",
        r#"{"ticks": 60, "keys": [[10, ["a"]], [12, []]], "pokes": []}"#,
        "lower",
    );
}

/// Tones in a program with a write queue and a `hud top` split (the STAT
/// interrupt): played from a handler, an actor and a `proc`, struck on a
/// `goto`'s tick and on a scene's LCD-off first tick, and sounding
/// through both.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_tones_with_a_queue_and_a_hud() {
    agrees_or_is_refused(
        "rv132tonehud",
        r#"game ToneHud { target: dmg, edition: 1 }
sfx ping: tone E6 to A6 for 7
sfx low: tone C3 for 3
var t: u16 = 0
proc beep() { play low }
actor Noisy 8x8 {
  every frame {
    if t % 9 == 0 { play ping }
  }
}
scene A {
  hud top 1
  on press a { play ping }
  text "A {t}" at (0, 0) on fixed
  spawn Noisy()
  every frame {
    t += 1
    text "{t}" at (2, 0) on fixed
    if t % 25 == 0 {
      beep()
      goto B
    }
  }
  loop { yield }
}
scene B {
  play ping
  text "B" at (0, 0)
  every frame {
    t += 1
    if t % 13 == 0 {
      play low
      goto A
    }
  }
  loop { yield }
}
start A
"#,
        KEYS,
        "lower",
    );
}

const KEYS: &str =
    r#"{"ticks": 240, "keys": [[5, ["a"]], [6, []], [40, ["a"]], [41, []]], "pokes": []}"#;

/// A tone played in a `cut`'s body, which runs between ticks, and one
/// sounding through a `cut fade`.
#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv132_tones_and_cuts() {
    agrees_or_is_refused(
        "rv132tonecut",
        r#"game ToneCut { target: dmg, edition: 1 }
sfx ping: tone E6 to A6 for 7
sfx long: tone C4 to C5 for 40
var t: u16 = 0
scene A {
  text "A" at (0, 0)
  every frame { t += 1 }
  wait 3
  cut { play ping }
  wait 5
  play long
  cut fade 8 { text "B" at (0, 0) }
  wait 2
  cut {
    play ping
    play long
  }
  loop { yield }
}
start A
"#,
        &ticks(90),
        "lower",
    );
}
