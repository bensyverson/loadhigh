//! Review rv153's cut findings fixed (leaf hHFjRo; patterns.md Errata 85
//! to 87): the `every N` timers a cut freezes under another suspension and
//! in a fade-in freeze, by trace against the interpreter; and the palette
//! the ROM shows through a faded-in scene's first-tick cut and after the
//! next scene start, read from BGP, since the trace holds no palette.

use crate::cuts::{RBGP, lowered, register_trace};
use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A bare cut in the first tick of a scene a cut's `goto` faded in lifts
/// inside the freeze (ldh-interp lifts it at the start of phase 3 of the
/// tick after), so the scene's `every 2`, walked before the cutter, counts
/// in phase 2 of the first tick after the freeze, and the ROM's lift gives
/// it nothing back (cut_timers.rs ▸ lift, carry set). Later, a `cut fade
/// 2` inside the scene's own `suspend others`, beside an actor's `every
/// 3`: the outer suspension froze both trails in phase 2 of the cut's
/// tick and still freezes them at its lift, so neither the issue's count
/// nor the lift's applies (cut_timers.rs ▸ no_bits).
const TIMERS: &str = r#"game CutTimers { target: dmg, edition: 1 }
var c: u8 = 0
var e3: u8 = 0
var m: u8 = 0
var n: u8 = 0
actor T3 8x8 {
  every 3 { e3 += 1 }
}
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 3 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every 2 { c += 1 }
  cut { m = c }
  wait 3
  spawn T3()
  wait 2
  suspend others {
    cut fade 2 { n += 1 }
    wait 4
  }
  n += 10
  wait 99
}
start Title
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_timers_through_a_first_tick_cut_and_a_cut_under_suspend_agree() {
    must_agree("fix153-timers", TIMERS, &ticks(40));
}

const FIRST_TICK: &str = r#"game FirstTickPal { target: dmg, edition: 1 }
var b: u8 = 0
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 5 { goto Play }
}
scene Play {
  text "PLAY" at (1, 1)
  every frame { b += 1 }
  cut fade 2 { m = b }
  m += 10
  wait 99
}
start Title
"#;

/// Rulings ▸ Hundred-third round 2 on the screen: a `cut fade 2` issued
/// in Play's first tick (8), after a `cut fade 5`'s `goto`, holds its
/// fade out until the freeze ends, so the screen fades in over ticks 9 to
/// 13, out over 14 and 15, and in again over 16 and 17 after the body.
/// The ROM's fade out overwrote the fade in from tick 9 before (review
/// rv153 F2).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_first_tick_cuts_fade_out_waits_for_the_fade_in() {
    let lir = lowered("fix153-first-pal", FIRST_TICK);
    let Some(bgp) = register_trace("fix153-first-pal", &lir, RBGP, 21) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // Tick t's frame at record t + 1: Title's fade out of 5 over ticks 3
    // to 7; Play's first tick (8) blank; its fade in of 5 (shifts 3, 2, 2,
    // 1, 0); the held fade out of 2; the body; the fade in of 2.
    let want: Vec<i64> = vec![
        0xE4, 0xE4, 0xE4, 0xE4, 0x90, 0x90, 0x40, 0x00, 0x00, 0x00, 0x40, 0x40, 0x90, 0xE4, 0x90,
        0x00, 0x40, 0xE4, 0xE4,
    ];
    assert_eq!(bgp[1..20].to_vec(), want, "{bgp:x?}");
}

const HANDED_ON: &str = r#"game HandedOnPal { target: dmg, edition: 1 }
var m: u8 = 0
scene Title {
  text "TITLE" at (1, 1)
  wait 2
  cut fade 4 { goto Mid }
}
scene Mid {
  text "MID" at (1, 1)
  m += 1
  goto End
}
scene End {
  text "END" at (1, 1)
  wait 99
}
start Title
"#;

/// A fade-in handed to Mid, which goes on to End in its first tick: End's
/// start drops it with the freeze, and its palettes start as the identity
/// (04 §7 ▸ The background's palette); the ROM went on fading in over
/// End's first ticks before (review rv153 F4).
#[test]
fn the_next_scene_start_drops_a_handed_fade_in_from_the_screen() {
    let lir = lowered("fix153-handed-pal", HANDED_ON);
    let Some(bgp) = register_trace("fix153-handed-pal", &lir, RBGP, 14) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    // Tick t's frame at record t + 1: Title's fade out over ticks 3 to 6;
    // End starts in Mid's first tick (7), whose frame no one sees, and
    // from there every frame is unshifted.
    assert_eq!(bgp[4..8].to_vec(), vec![0xE4, 0x90, 0x40, 0x00], "{bgp:x?}");
    assert_eq!(bgp[8..14].to_vec(), vec![0xE4; 6], "{bgp:x?}");
}

const RETURNS: &str = r#"game CutReturns { target: dmg, edition: 1 }
var a: u8 = 0
var n: u8 = 0
actor Hero 8x8 {
  wait 3
  cut {
    n += 1
    if n == 1 { return }
    n += 5
  }
  n += 10
  wait 99
}
scene S {
  text "HI" at (1, 1)
  every frame { a += 1 }
  spawn Hero()
  wait 1
  cut fade 2 {
    n += 1
    if n == 1 { return }
    n += 5
  }
  n += 10
  wait 99
}
start S
"#;

/// A `return` in a cut body leaves only the body, as a proc body's does
/// (04 §7 ▸ `cut`, the body a proc body), and the trail goes on at its
/// resume tick. The backend lowers no `return` in a script yet, so this
/// stands guard for the day it does.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_in_a_cut_body_leaves_only_the_body_or_is_refused() {
    agrees_or_is_refused(
        "fix153-returns",
        RETURNS,
        &ticks(20),
        "`return` outside a proc or fn",
    );
}
