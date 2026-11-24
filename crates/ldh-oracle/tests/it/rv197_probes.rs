//! Review rv197's probes of e65b36a0 (SoundPublish's latch copy with
//! interrupts on, Publish's 10 M window).

use crate::rv114_probes::{must_agree, ticks};

/// A tick whose length sweeps across one frame in fine steps, a mark on
/// pulse one every tick. `base` iterations (about 60 M each, measured
/// with `ldh measure --logic-ticks 2` at base 200 and 340) bring the tick
/// near a frame; `a` (about 44 M an iteration) and `b` (a u8 add) take
/// every pair of 0..32 over 1024 ticks, so the tick's end walks across
/// the VBlank in steps of a few M. `head` opens the scene: a `text` there
/// gives the program a write queue, so each tick publishes a frame.
fn sweep_source(base: u16, head: &str) -> String {
    sweep_with(base, head, "")
}

/// [`sweep_source`] with `tail` ending each tick's body.
fn sweep_with(base: u16, head: &str, tail: &str) -> String {
    format!(
        r"game Sweep {{ target: dmg, edition: 1 }}
use std.sound
var t: u16 = 0
var acc: u16 = 0
var acc8: u8 = 0
var base: u16 = {base}
scene S {{
  {head}
  voices all
  every frame {{
    t +%= 1
    sound.pulse(.one, sound.Tone(), sound.pitch(36 + ((t & 7) as u8)))
    for i in 0..base {{ acc +%= 1 }}
    let a = (t & 31) as u8
    let b = ((t >> 5) & 31) as u8
    for i in 0..a {{ acc +%= 3 }}
    for i in 0..b {{ acc8 +%= 1 }}
    {tail}
  }}
  loop {{ yield }}
}}
start S
"
    )
}

/// The sound step took a latch in whichever VBlank first saw hSndSet set.
/// SoundPublish's store of hSndSet came before the tick's wTicks write
/// (runtime.asm ▸ MainLoop: `call SoundPublish`, then `ld hl, wTicks`,
/// `inc [hl]`), so a VBlank dispatched after that store and before the
/// wTicks write (`ret`, `ld hl, wTicks`: about 8 M) stepped tick k's marks
/// inside boundary run k, which the oracle files as tick k − 1's sound
/// (ldh-oracle gbcli/mod.rs ▸ run_rom). Before e65b36a0 every VBlank that
/// arrived during the 55 to 85 M interrupts-off copy dispatched there
/// too, after the `ei; ret`. This sweep tries to land a VBlank in the
/// window that remained. Red before Revision 1029: 10 of 1024 records
/// diverged (first at tick 251: that record held two ticks' pulse-one
/// strikes, the next none); with e65b36a0's sound.rs and queue.asm
/// reverted, 50 (first at tick 158). This program has no write queue, so
/// Revision 1029 moves the store to the tick's end, after the write.
#[test]
fn rv197_a_tick_ending_at_the_vblank_keeps_its_sound_in_its_own_record() {
    must_agree("rv197-sweep", &sweep_source(245, ""), &ticks(1024));
}

/// The same with a write queue, where the tick publishes a frame after
/// its wTicks write and step 5a runs only in the VBlank that takes it (06
/// ▸ VBlank handler, Revision 1029): a VBlank between SoundPublish and the
/// wTicks write finds no frame, so it leaves the latch to the take. Red
/// before: 4 of 1024 records diverged, first at tick 120.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv197_a_queued_tick_ending_at_the_vblank_keeps_its_sound_in_its_own_record() {
    must_agree(
        "rv197-sweep-queue",
        &sweep_source(245, r#"text "HI" at (1, 1)"#),
        &ticks(1024),
    );
}

/// The queued sweep restarting its scene every fourth tick from the end
/// of the tick's body, so a cut's VBlank step 1 lands across the tick's
/// end; one landing between SoundPublish and the wTicks write stepped the
/// latch there, so the record before held the cut tick's scene-start
/// stops. Revision 1029's step 1 steps only beside a published frame and
/// leaves that latch to FlushPublished, after the write.
fn cut_sweep(base: u16) -> String {
    sweep_with(base, r#"text "HI" at (1, 1)"#, "if (t & 3) == 0 { goto S }")
}

/// Pinned: with step 1's frame test removed, base 240 diverges first at
/// tick 55 (12 of the bases 230 to 260 diverge, the sweep below). The
/// pinned timing drifts as the lowering changes; the sweep keeps reach.
#[test]
fn rv197_a_cut_landing_before_the_ticks_write_keeps_its_sound_in_its_own_record() {
    must_agree("rv197-cut-240", &cut_sweep(240), &ticks(256));
}

/// The pin's sweep: every base from 230 to 260 agrees.
#[test]
#[ignore = "pre-release: 31 builds of 1024 ticks, about 100 s"]
fn prerelease_rv197_cuts_across_the_ticks_write_keep_their_sound() {
    let mut bad = Vec::new();
    for base in 230u16..=260 {
        let name = format!("rv197-cut-sweep-{base}");
        let r = std::panic::catch_unwind(|| must_agree(&name, &cut_sweep(base), &ticks(1024)));
        if r.is_err() {
            bad.push(base);
        }
    }
    assert!(bad.is_empty(), "diverging bases: {bad:?}");
}
