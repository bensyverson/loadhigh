//! Review rv197's probes of e65b36a0 (SoundPublish's latch copy with
//! interrupts on, Publish's 10 M window).

use crate::rv114_probes::{must_agree, ticks};

/// A tick whose length sweeps across one frame in fine steps, a mark on
/// pulse one every tick. `base` iterations (about 60 M each, measured
/// with `ldh measure --logic-ticks 2` at base 200 and 340) bring the tick
/// near a frame; `a` (about 44 M an iteration) and `b` (a u8 add) take
/// every pair of 0..32 over 1024 ticks, so the tick's end walks across
/// the VBlank in steps of a few M.
fn sweep_source(base: u16) -> String {
    format!(
        r"game Sweep {{ target: dmg, edition: 1 }}
use std.sound
var t: u16 = 0
var acc: u16 = 0
var acc8: u8 = 0
var base: u16 = {base}
scene S {{
  voices all
  every frame {{
    t +%= 1
    sound.pulse(.one, sound.Tone(), sound.pitch(36 + ((t & 7) as u8)))
    for i in 0..base {{ acc +%= 1 }}
    let a = (t & 31) as u8
    let b = ((t >> 5) & 31) as u8
    for i in 0..a {{ acc +%= 3 }}
    for i in 0..b {{ acc8 +%= 1 }}
  }}
  loop {{ yield }}
}}
start S
"
    )
}

/// The sound step takes a latch in whichever VBlank first sees hSndSet
/// set. SoundPublish's store of hSndSet comes before the tick's wTicks
/// write (runtime.asm ▸ MainLoop: `call SoundPublish`, then `ld hl,
/// wTicks`, `inc [hl]`), so a VBlank dispatched after that store and
/// before the wTicks write (`ret`, `ld hl, wTicks`: about 8 M) steps tick
/// k's marks inside boundary run k, which the oracle files as tick k − 1's
/// sound (ldh-oracle gbcli/mod.rs ▸ run_rom). Before e65b36a0 every VBlank
/// that arrived during the 55 to 85 M interrupts-off copy dispatched
/// there too, after the `ei; ret`. This sweep tries to land a VBlank in
/// the window that remains. Red: 10 of 1024 records diverge (first at
/// tick 251: that record holds two ticks' pulse-one strikes, the next
/// none); with e65b36a0's sound.rs and queue.asm reverted, 50 (first at
/// tick 158). So the commit narrows a divergence it did not introduce.
#[test]
#[ignore = "red: rv197 F2"]
fn rv197_a_tick_ending_at_the_vblank_keeps_its_sound_in_its_own_record() {
    must_agree("rv197-sweep", &sweep_source(245), &ticks(1024));
}
