//! Step 4.6d (project/2026-11-27-typed-backend-design.md ▸ Step 4.6d;
//! leaf BzqakT): a two-byte place shifted by three bits shifts in
//! `B` and `C` behind `Switches::shift_regs`, the form it already uses
//! past three bits (at one and two bits the memory form is shorter). The
//! emitted assembly is checked with the switch on and
//! off, and the module's smoke runs signed and unsigned shifts, left and
//! right, against the interpreter.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

const SHIFTS: &str = r"game GbShifts { target: dmg, edition: 1 }
var s: i16 = -1000
var u: u16 = 40000
var a: i16 = 0
var b: i16 = 0
var c: i16 = 0
var d: i16 = 0
var e: i16 = 0
var f: i16 = 0
var p: u16 = 0
var q: u16 = 0
var r: u16 = 0
var m: u16 = 0
var n: u16 = 0
var o: u16 = 0
var z: u8 = 0
scene S {
  every frame {
    a = s >> 1
    b = s >> 2
    c = s >> 3
    d = s << 1
    e = s << 2
    f = s << 3
    p = u >> 1
    q = u >> 2
    r = u >> 3
    m = u << 1
    n = u << 2
    o = u << 3
    z = z +% 1
    s = s +% 211
    u = u +% 509
    if z == 100 { s = -5 }
    if z == 150 { s = 255 }
    if z == 200 { u = 255 }
  }
  loop { yield }
}
start S
";

/// The scripts' and routines' code of `source` under `sw`.
fn code_of(sw: Switches) -> String {
    let asm = ldh_gb::track_with(sw, || lowered("gbshifts", SHIFTS).expect("emits").1);
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

fn with(on: bool) -> Switches {
    let mut sw = Switches::DEFAULT;
    sw.shift_regs = on;
    sw
}

/// With the switch on a two-byte shift of three bits goes through `B` and
/// `C`, `sra b` / `rr c` for the signed right shifts; shifts of one and two
/// bits and every shift with it off walk the bytes through `[hl]`.
#[test]
fn a_two_byte_shift_of_three_bits_goes_through_b_and_c() {
    let on = code_of(with(true));
    assert_eq!(on.matches("\tsra b\n\trr c\n").count(), 3, "{on}");
    assert_eq!(on.matches("\tsrl b\n\trr c\n").count(), 3, "{on}");
    assert_eq!(on.matches("\tsla c\n\trl b\n").count(), 6, "{on}");
    for kept in ["\tsra [hl]\n", "\tsrl [hl]\n", "\tsla [hl]\n"] {
        assert!(on.contains(kept), "one and two bits keep {kept:?}:\n{on}");
    }
    let off = code_of(with(false));
    for want in ["\tsra [hl]\n", "\tsrl [hl]\n", "\tsla [hl]\n"] {
        assert!(off.contains(want), "{want:?} missing:\n{off}");
    }
    assert!(!off.contains("\tsra b\n"), "{off}");
    assert!(!off.contains("\tsla c\n"), "{off}");
}

/// Signed and unsigned two-byte shifts, left and right, one to three bits,
/// across the carry between bytes and through negative values.
#[test]
fn two_byte_shifts_in_registers_agree_with_the_interpreter() {
    ldh_gb::track_with(with(true), || {
        must_agree("gbshifts-on", SHIFTS, &ticks(260));
    });
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_two_byte_shifts_in_memory_agree_with_the_interpreter() {
    ldh_gb::track_with(with(false), || {
        must_agree("gbshifts-off", SHIFTS, &ticks(260));
    });
}
