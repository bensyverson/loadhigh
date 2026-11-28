//! Review rv143's probes of commit 1823a373 (ldh-gb's flat wide rows and
//! register tracker: track.rs, flow.rs, chain.rs; patterns.md Errata 71).
//! Built ROMs against the interpreter for the rows' edge cases, and the
//! tracker's rules on hand-written code where no generated program
//! reaches them.

use crate::rv114_probes::{must_agree, ticks};

/// `body` as a script section, tracked, from its first line on.
fn tracked(body: &str) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    let out = ldh_gb::track_code(&code);
    out[out.find("S0_B0:\n").expect("the label") + 7..].to_owned()
}

/// Temporaries shifted in place through `HL` (`ld hl, hT0 + n`, which
/// leaves `H` unknown) and then read again: the tracker must forget the
/// temporary's old value, which `A` and other registers still hold, at
/// the shift's store through `[hl]`. One and two bytes, by one to three
/// bits (unrolled through `HL`) and by more (one byte: a counted loop),
/// signed and unsigned, then each result combined with its own unshifted
/// value; and a one-byte temporary read right after its shift, while `A`
/// still holds its unshifted value (track.rs ▸ place's `H` test: with
/// any `[hl]` taken for the record, the reload is dropped).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv143_shifted_temporaries_are_read_again() {
    must_agree(
        "rv143-tmpshift",
        r"game Rv143TmpShift { target: dmg, edition: 1 }
var g: i8 = -100
var h: u8 = 77
var a: i16 = -1234
var b: u16 = 4660
var w1: i8 = 0
var w2: u8 = 0
var w3: i16 = 0
var w4: i16 = 0
var w5: u16 = 0
var w6: u8 = 0
var w7: i8 = 0
var w8: u16 = 0
var w9: u8 = 0
var w10: i16 = 0
scene S {
  every frame {
    w1 = (g +% 3) >> 1
    w2 = (h +% 5) << 2
    w3 = (a +% 1) >> 2
    w4 = ((a +% 1) >> 1) +% (a +% 1)
    w5 = ((b +% 3) << 3) -% (b +% 3)
    w6 = ((h +% 9) >> 5) +% (h +% 9)
    w7 = ((g -% 7) >> 6) +% (g -% 7)
    w8 = ((b ^ 255) >> 1) | (b ^ 255)
    w9 = ((h +% 9) >> 2) +% 1
    w10 = ((a +% 5) >> 1) +% 1
    g = g +% 37
    h = h +% 23
    a = a +% 301
    b = b +% 777
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// Expressions deep enough to hold several wide temporaries at once,
/// each a sum or difference of others, so a result's temporary may sit
/// beside or over an operand's (chain.rs ▸ overlaps_ahead).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv143_nested_wide_temporaries_agree() {
    must_agree(
        "rv143-nested",
        r"game Rv143Nested { target: dmg, edition: 1 }
var a: i16 = -300
var b: i16 = 1000
var c: i16 = 250
var d: i16 = -7
var p: px = 3.25
var q: px = -1.5
var s1: i16 = 0
var s2: i16 = 0
var s3: px = 0
var s4: i16 = 0
scene S {
  every frame {
    s1 = ((a +% b) +% (c +% d)) -% (a -% c)
    s2 = ((a +% 1) +% (b +% 2)) -% (c +% s1)
    s3 = ((p + q) - (q - p)) + (p - 1)
    s4 = (a -% (b -% (c -% (d -% a)))) +% 1
    a = a +% 97
    b = b -% 211
    c = c +% 13
    d = d -% 1
    p = p + 0.75
    q = q - 0.5
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// Constants whose low byte is zero, added and subtracted (chain.rs
/// copies those bytes and starts the chain at the first other byte),
/// with a borrow out of the high byte; saturating sums and differences
/// by such constants, which must still operate on every byte; masks that
/// keep or clear whole bytes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv143_constants_with_zero_low_bytes_agree() {
    must_agree(
        "rv143-zerolow",
        r"game Rv143ZeroLow { target: dmg, edition: 1 }
var b: u16 = 200
var a: i16 = -600
var p: px = 1.5
var s1: u16 = 0
var s2: u16 = 0
var s3: u16 = 0
var s4: u16 = 0
var s5: u16 = 0
var s6: i16 = 0
var s7: i16 = 0
var s8: u16 = 0
var s9: px = 0
var s10: u16 = 0
var s11: u16 = 0
scene S {
  every frame {
    s1 = b -% 256
    s2 = b +% 512
    s3 = b -% 4608
    s4 = b +| 256
    s5 = b -| 768
    s6 = a -% 256
    s7 = (a +% 1) +% 768
    s8 = (b & 65280) ^ 65280
    s9 = p - 2
    s10 = (b +% 1) -| 512
    s11 = (b +% 1) +| 61440
    b = b +% 1543
    a = a +% 389
    p = p + 0.75
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// A byte read, then stepped in memory (`inc [hl]` / `dec [hl]` through a
/// constant `HL` or the record's), then read again in the same straight
/// line: the step is a store of an unknown value, so the second read
/// must load it.
#[test]
fn rv143_a_byte_stepped_in_memory_is_read_again() {
    must_agree(
        "rv143-incmem",
        r"game Rv143IncMem { target: dmg, edition: 1 }
var k: u8 = 250
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
actor Box 8x8 {
  n: u8 = 3
  every frame {
    w1 = n
    n += 1
    w2 = n
    n -= 2
    w3 = n
    w4 = k
    k += 1
    w5 = k
    k -= 3
    w6 = k
  }
}
pool boxes: Box[1]
scene S {
  spawn Box(n: 254) in boxes
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// A `jr` to `@+3` (calls.rs ▸ spawn's `ok`, `jr z, @+3` over `inc a`)
/// arrives at an instruction that is no label, with `A` 0 where the
/// straight line has it 1; the tracker steps through as if the jump fell
/// through, so it believes the temporary holds 1, and drops a later store
/// of 1 to it. No lowering today puts such a store between the spawn and
/// the label of its `if`, so no program reaches it.
/// The text ends in `jp hl`, which reads every temporary: since 06
/// Revision 1938 a store before a `ret` is dead anyway (leaf hcT1Nr).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv143_f1_a_relative_jump_target_forgets_what_is_known() {
    let out = tracked(
        "\tld a, h\n\tor l\n\tld a, 0\n\tjr z, @+3\n\tinc a\n\tldh [hT0 + 0], a\n\tld a, 1\n\tldh [hT0 + 0], a\n\tjp hl\n",
    );
    assert!(
        out.ends_with("\tld a, 1\n\tldh [hT0 + 0], a\n\tjp hl\n"),
        "the second store was dropped:\n{out}"
    );
}
