//! Step 4.2's selection rules (project/2026-11-27-typed-backend-design.md
//! ▸ Step 4.2; leaf mvgVEu), each behind its own switch in ldh-gb's
//! `Switches`: a constant stored through `HL` is `ld [hl], n`; a byte
//! compare with the constant on the left is swapped; a compare of two
//! places goes through `C` alone; `cp 0` before a jump on Z or C is
//! `and a`; a load of a constant `A` already holds is dropped. Each rule's
//! emitted assembly is checked with its switch on and off, and the
//! module's smoke runs one program using every rule against the
//! interpreter.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

/// The scripts' and routines' code of `source`'s assembly under `sw`,
/// from the first script block on.
fn code_of(name: &str, source: &str, sw: Switches) -> String {
    let asm = ldh_gb::track_with(sw, || lowered(name, source).expect("emits").1);
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

/// The default with one rule off.
fn without(f: impl FnOnce(&mut Switches)) -> Switches {
    let mut sw = Switches::DEFAULT;
    f(&mut sw);
    sw
}

const CONST_STORE: &str = r"game GbSelConst { target: dmg, edition: 1 }
record Cell { a: u8 = 1, b: u8 = 2, c: u8 = 3 }
var cells: Cell[3]
var t: u8 = 0
var seen: u8 = 0
proc clear(inout c: Cell, k: u8) {
  c.a = 0
  c.b = 7
  c.c = c.c +% k
}
scene S {
  every frame {
    clear(&cells[t & 1], t)
    seen = seen +% cells[0].b +% cells[1].a +% cells[t & 1].c
    t += 1
  }
  loop { yield }
}
start S
";

/// (a) A constant stored through a pointer is `ld [hl], n` after the
/// prologue; with the switch off it goes through `A` and `C`.
#[test]
fn a_constant_stored_through_hl_is_ld_hl_n() {
    let on = code_of("gbsel-const", CONST_STORE, Switches::DEFAULT);
    assert!(on.contains("\tld [hl], 7\n"), "{on}");
    assert!(on.contains("\tld [hl], 0\n"), "{on}");
    assert!(!on.contains("\tld a, 7\n\tld c, a\n"), "{on}");
    let off = code_of(
        "gbsel-const",
        CONST_STORE,
        without(|s| s.const_store = false),
    );
    assert!(!off.contains("\tld [hl], 7\n"), "{off}");
    assert!(off.contains("\tld a, 7\n\tld c, a\n"), "{off}");
}

const COMPARES: &str = r"game GbSelCmp { target: dmg, edition: 1 }
var x: u8 = 0
var y: u8 = 9
var s: i8 = -128
var w: u8 = 0
var v: u8 = 0
scene S {
  every frame {
    w = 0
    if 5 < x { w = w | 1 }
    if 5 <= x { w = w | 2 }
    if 5 > x { w = w | 4 }
    if 5 >= x { w = w | 8 }
    if 5 == x { w = w | 16 }
    if 0 != x { w = w | 32 }
    if -3 < s { w = w | 64 }
    if 255 > x { w = w | 128 }
    v = 0
    if x < y { v = v | 1 }
    if x <= y { v = v | 2 }
    if x > y { v = v | 4 }
    if x >= y { v = v | 8 }
    if x == y { v = v | 16 }
    if x == 0 { v = v | 32 }
    if x != 0 { v = v | 64 }
    x = x +% 1
    s = s +% 1
    if x & 7 == 0 { y = y +% 3 }
  }
  loop { yield }
}
start S
";

/// (b) A constant on the left of a byte compare goes to the right with the
/// condition swapped: `5 < x` is `x > 5`, `cp 6`, with no `cp c`.
#[test]
fn a_constant_on_the_left_of_a_compare_is_swapped_to_the_right() {
    let sw = without(|s| s.compare_in_c = false);
    let on = code_of("gbsel-cmp", COMPARES, sw);
    // 5 < x is x > 5: cp 6, x >= 6 on no carry.
    assert!(on.contains("\tcp 6\n"), "{on}");
    // 5 >= x is x <= 5: cp 6 too; 5 == x is x == 5.
    assert!(on.contains("\tcp 5\n"), "{on}");
    // Only the eight compares of two places go through C.
    assert_eq!(on.matches("\tcp c\n").count(), 5, "{on}");
    let off = code_of(
        "gbsel-cmp",
        COMPARES,
        without(|s| {
            s.compare_in_c = false;
            s.compare_swap = false;
        }),
    );
    assert!(off.matches("\tcp c\n").count() > 5, "{off}");
}

/// (b) A compare of two places loads the right one into `C` first and the
/// left into `A`, with no copy through `B`.
#[test]
fn a_compare_of_two_places_goes_through_c_alone() {
    let on = code_of("gbsel-cmp", COMPARES, Switches::DEFAULT);
    assert!(!on.contains("\tld a, b\n\tcp c\n"), "{on}");
    assert_eq!(on.matches("\tcp c\n").count(), 5, "{on}");
    let off = code_of("gbsel-cmp", COMPARES, without(|s| s.compare_in_c = false));
    assert_eq!(off.matches("\tld a, b\n\tcp c\n").count(), 5, "{off}");
}

/// (c) `cp 0` before a jump on Z (or C) is `and a`.
#[test]
fn cp_zero_before_a_jump_on_z_is_and_a() {
    let on = code_of("gbsel-cmp", COMPARES, Switches::DEFAULT);
    assert!(!on.contains("\tcp 0\n"), "{on}");
    let off = code_of("gbsel-cmp", COMPARES, without(|s| s.cp_zero = false));
    assert!(off.contains("\tcp 0\n"), "{off}");
    assert_eq!(
        on.matches("\tand a\n").count(),
        off.matches("\tand a\n").count() + off.matches("\tcp 0\n").count(),
        "{on}"
    );
}

const A_HOLDS: &str = r"game GbSelHolds { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var t: u8 = 0
scene S {
  every frame {
    a = 9
    b = 9
    if t & 1 == 0 { c = 9 } else { c = 8 }
    t += 1
  }
  loop { yield }
}
start S
";

/// (e) A load of a constant `A` already holds is dropped: `a = 9 / b = 9`
/// loads 9 once.
#[test]
fn a_constant_a_already_holds_is_not_loaded_again() {
    let on = code_of("gbsel-holds", A_HOLDS, Switches::DEFAULT);
    let off = code_of("gbsel-holds", A_HOLDS, without(|s| s.a_holds = false));
    assert!(
        on.matches("\tld a, 9\n").count() < off.matches("\tld a, 9\n").count(),
        "on:\n{on}\noff:\n{off}"
    );
}

/// (e) A load of a constant `A` held on only one way in stays, and
/// `xor a` stays where the flags it sets are read.
#[test]
fn a_constant_held_on_one_way_in_only_or_whose_flags_are_read_stays() {
    let body = "\tld a, [$C010]\n\tand a\n\tjr z, S0_B2\n\tld a, 3\n\tjp S0_B3\nS0_B2:\n\tld a, 4\nS0_B3:\n\tld a, 3\n\tld [$C020], a\n\txor a\n\tld [$C021], a\n\txor a\n\tjp z, S0_B4\nS0_B4:\n\tret\n";
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    let out = ldh_gb::track_with(Switches::DEFAULT, || ldh_gb::track_code(&code));
    assert_eq!(out.matches("\tld a, 3\n").count(), 2, "{out}");
    assert_eq!(out.matches("\txor a\n").count(), 2, "{out}");
    // Every way in holding it: the reload goes, and an `xor a` whose flags
    // `or 1` overwrites.
    let body = "\tld a, [$C010]\n\tand a\n\tld a, 3\n\tjr z, S0_B2\n\tld [$C030], a\n\tjp S0_B3\nS0_B2:\n\tld [$C031], a\nS0_B3:\n\tld a, 3\n\tld [$C020], a\n\txor a\n\tld [$C021], a\n\txor a\n\tld [$C022], a\n\tor 1\n\tld [$C023], a\n\tret\n";
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    let out = ldh_gb::track_with(Switches::DEFAULT, || ldh_gb::track_code(&code));
    assert_eq!(out.matches("\tld a, 3\n").count(), 1, "{out}");
    assert_eq!(out.matches("\txor a\n").count(), 1, "{out}");
}

/// The module's smoke: every rule on, a program using each agrees with the
/// interpreter as its compares step across their bounds.
#[test]
fn every_selection_rule_on_agrees_with_the_interpreter() {
    must_agree("gbsel-cmp", COMPARES, &ticks(300));
    must_agree("gbsel-const", CONST_STORE, &ticks(20));
    must_agree("gbsel-holds", A_HOLDS, &ticks(20));
}

/// Every rule off, the same programs agree (the switch's off side).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_selection_rule_off_agrees_with_the_interpreter() {
    let off = Switches {
        const_store: false,
        compare_swap: false,
        compare_in_c: false,
        cp_zero: false,
        a_holds: false,
        ..Switches::DEFAULT
    };
    ldh_gb::track_with(off, || {
        must_agree("gbsel-cmp-off", COMPARES, &ticks(300));
        must_agree("gbsel-const-off", CONST_STORE, &ticks(20));
        must_agree("gbsel-holds-off", A_HOLDS, &ticks(20));
    });
}
