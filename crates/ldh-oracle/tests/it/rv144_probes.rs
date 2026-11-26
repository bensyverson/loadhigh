//! Review rv144's probes of commits 579f9cce (Publish clears hTickReady
//! with interrupts off; `cell 16` settiles) and 0d9d909a (MainLoop tests
//! its flags and halts with interrupts off). Each runs a built ROM under
//! gbcli's every-instruction `--until` on an invariant of the handshake
//! the commits rely on, stated from the hardware layer's flags rather
//! than from the fix (halt_windows.rs checks the `halt`'s own entry):
//!
//! - a tick never starts under an untaken frame: at `MainLoop.tick`,
//!   hFrameReady is clear;
//! - no wake is lost: once a tick with the display on has published,
//!   only a VBlank clears hFrameReady, and that VBlank sets hTickReady,
//!   which only Publish clears; so MainLoop never sleeps after such a
//!   tick with hFrameReady already clear (a VBlank took the frame and
//!   its wake was dropped: a lag frame only the ROM has);
//! - a set hTickReady means the display is on: `MainLoop.tick` is never
//!   reached with hLcdOff set;
//! - the budgeted drain ends inside VBlank, even when the VBlank that
//!   takes the frame lands in MainLoop's or Publish's interrupts-off
//!   window (06 ▸ Interrupts: B = 170 lands before line 0's mode 3; ending
//!   by line 0 is the stricter bound checked here).

use std::path::PathBuf;

use gbcli_protocol::{ErrorCode, Op, RunArgs};
use ldh_oracle::gbcli::{HarnessError, Serve};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, pre_release_wall_guard, workdir};

/// A tick starting under an untaken frame, or with the display off.
const TICK_UNDER_FRAME: &str = "pc == MainLoop.tick && ([hFrameReady] != 0 || [hLcdOff] != 0)";
/// MainLoop going to sleep after a display-on tick whose frame a VBlank
/// has taken without leaving the wake.
const LOST_WAKE: &str = "pc == MainSleep && [hTickOff] == 0 && [hFrameReady] == 0";
/// The budgeted drain (the display on: FlushPublished drains through
/// DrainCore too) ending outside VBlank.
const LATE_DRAIN: &str = "pc == DrainExit && [hLcdOff] == 0 && mode != 1";

/// The ROM built from `source`, with gbcli's binary and the work folder;
/// None when the test skips.
fn rom(name: &str, source: &str) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("rv144", name);
    let rom = build(&bin, &work, name, &asm)?;
    Some((bin, work, rom))
}

/// Runs `source`'s ROM `frames` frames from boot; panics if `cond` ever
/// holds, with the stop and `reads`.
fn never(name: &str, source: &str, frames: u64, cond: &str) {
    never_after(name, source, 0, frames, cond, None);
}

/// [`never`], but `cond` is tested only after the first `skip` frames,
/// which run at gbcli's frame cadence (the every-instruction test is the
/// cost).
fn never_after(
    name: &str,
    source: &str,
    skip: u64,
    frames: u64,
    cond: &str,
    guard: Option<gbcli_protocol::WallGuardSeconds>,
) {
    let Some((bin, work, rom)) = rom(name, source) else {
        return;
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    serve.set_wall_guard(guard);
    if skip > 0 {
        match serve.call(Op::Run(RunArgs {
            frames: Some(skip),
            ..RunArgs::default()
        })) {
            Ok(_) => {}
            Err(HarnessError::Gbcli { error, .. }) if error.code == ErrorCode::BudgetExhausted => {}
            Err(e) => panic!("{name}: {e}"),
        }
    }
    let ran = serve.call(Op::Run(RunArgs {
        until: Some(cond.to_owned()),
        frames: Some(frames),
        read: vec!["u16[wTicks]".to_owned(), "ly".to_owned(), "t".to_owned()],
        ..RunArgs::default()
    }));
    match ran {
        Err(HarnessError::Gbcli { error, .. }) if error.code == ErrorCode::BudgetExhausted => {}
        Err(e) => panic!("{name}: {e}"),
        Ok(made) => panic!("{name}: `{cond}` held: {:?} {:?}", made.stop, made.reads),
    }
}

/// Each tick busy-waits `lim` passes, `step` more every eight ticks, then
/// 0 to 7 passes of a second loop, cycling, so ticks end all over the
/// frame at a finer grain than one outer pass (about 45 M); `hud` is a
/// line in the scene; it draws a text each tick, so it has a write queue.
fn sweep(lim: u16, step: u16, hud: &str) -> String {
    format!(
        r#"game Rv144Sweep {{ target: dmg, edition: 1 }}
var n: u8 = 0
var k: u8 = 0
var j: u8 = 0
var i: u16 = 0
var lim: u16 = {lim}
scene S {{
{hud}  text "AB" at (0, 1) on bg
  loop {{
    n += 1
    k += 1
    if k == 8 {{
      k = 0
      lim += {step}
    }}
    i = 0
    while i < lim max 4000 {{ i += 1 }}
    j = 0
    while j < k max 8 {{ j += 1 }}
    text "N{{n}}" at (0, 2) on bg
    yield
  }}
}}
start S
"#
    )
}

/// The sweep: tick ends cross the frame's end (near lim 375) without and
/// with a HUD, and a cut lands at every point after a tick (cut_sweep).
#[test]
#[ignore = "pre-release: sweeps tick ends through the frame at gbcli's every-instruction stop test"]
fn prerelease_rv144_no_tick_starts_under_a_frame_and_no_wake_is_lost() {
    let both = format!("({TICK_UNDER_FRAME}) || ({LOST_WAKE})");
    let long = Some(pre_release_wall_guard());
    never_after("r144sweep", &sweep(300, 1, ""), 0, 1200, &both, long);
    never_after(
        "r144sweephud",
        &sweep(300, 1, "  hud top 1\n"),
        0,
        1200,
        &both,
        long,
    );
    never_after("r144cut", &cut_sweep(1900, ""), 0, 200, &both, long);
    never_after(
        "r144cuthud",
        &cut_sweep(1900, "  hud top 2\n"),
        0,
        200,
        &both,
        long,
    );
}

/// The same invariants where the ticks' ends first cross the frame's end:
/// with Publish's two stores made with interrupts on (its `di` dropped), a
/// VBlank between them took the frame and lost its wake at frame 43, line
/// 146. Pinned, as halt_windows.rs's are: the timing drifts with the
/// lowering, so the sweep above is the check that does not.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv144_ticks_near_the_frame_end_neither_start_under_a_frame_nor_lose_a_wake() {
    let both = format!("({TICK_UNDER_FRAME}) || ({LOST_WAKE})");
    never_after("r144near", &sweep(368, 1, ""), 36, 10, &both, None);
}

/// Ticks outrunning frames: one tick a frame at most, since a tick waits
/// for a VBlank since the last one's end. Since 0d9d909a MainLoop tests
/// hTickReady before it halts, so a flag nothing clears runs ticks back
/// to back; without a write queue only the clear at the tick's end paces
/// them, and halt_windows.rs's no-queue invariant, a check at the
/// `halt`, never fires on a ROM that never halts.
const TICKS_OUTRUN_FRAMES: &str = "u16[wTicks] > frame";

/// A tick a frame without a write queue (no text, no display).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv144_a_program_without_a_queue_ticks_at_most_once_a_frame() {
    let src = r#"game Rv144Paced { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  loop {
    n += 1
    yield
  }
}
start S
"#;
    never("r144paced", src, 60, TICKS_OUTRUN_FRAMES);
}

/// The same with a write queue and a HUD, where Publish's clear paces.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv144_a_program_with_a_queue_ticks_at_most_once_a_frame() {
    let src = r#"game Rv144PacedQ { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  hud top 1
  loop {
    n += 1
    text "N{n}" at (0, 2) on bg
    yield
  }
}
start S
"#;
    never("r144pacedq", src, 60, TICKS_OUTRUN_FRAMES);
}

/// A scene restarting itself after a growing wait, so its cut lands at
/// every point after the tick: no tick starts with the display off or
/// under the untaken frame the cut leaves for FlushPublished.
fn cut_sweep(n: u16, hud: &str) -> String {
    format!(
        r#"game Rv144Cut {{ target: dmg, edition: 1 }}
var n: u16 = {n}
var i: u16 = 0
scene S {{
{hud}  text "AB" at (0, 1) on bg
  yield
  n += 3
  i = 0
  while i < n max 4000 {{ i += 1 }}
  text "CD" at (0, 2) on bg
  goto S
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv144_cuts_with_a_hud_agree() {
    must_agree(
        "r144cuthudagree",
        &cut_sweep(1900, "  hud top 2\n"),
        &ticks(40),
    );
}

/// 170 of B each tick: a header (8) and two 76-glyph entries (81 each),
/// in a scene with a HUD (HudFrame runs before the drain) and a sprite
/// (the DMA does), every drain spending the whole budget; the ticks'
/// ends sweep the frame so the VBlank that takes a frame lands in
/// MainLoop's and Publish's interrupts-off windows too.
fn full_budget(lim: u16) -> String {
    let row = "ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOPQRSTUVWX";
    format!(
        r#"game Rv144Budget {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
var k: u8 = 0
var j: u8 = 0
var i: u16 = 0
var lim: u16 = {lim}
actor Ball 8x8 sprite ball {{
  every frame {{ pos.x += 1 }}
}}
scene S allow tear {{
  hud top 1
  spawn Ball(pos: (20, 40))
  loop {{
    k += 1
    if k == 8 {{
      k = 0
      lim += 1
    }}
    i = 0
    while i < lim max 4000 {{ i += 1 }}
    j = 0
    while j < k max 8 {{ j += 1 }}
    text "{row}" at (0, 2) on bg
    text "{row}" at (0, 10) on bg
    yield
  }}
}}
start S
"#
    )
}

/// A time bound, so pre-release. Measured 2026-11-16 at lim 255 over 150
/// frames, whose tick ends cross the frame's end (rv144's drain_end.py, a
/// scratch script: gbcli `run --frames 1`, then `--until pc == VBlank`,
/// then `--until` DrainExit, each frame): the VBlank handler's entry is
/// 11 M after VBlank begins from the `halt`, 21 M at worst (the VBlank
/// landing in MainLoop's test), and the drain ends 1,096 M after at worst,
/// against VBlank's 1,140 and line 0's mode 3 at 1,160.
#[test]
#[ignore = "pre-release: a time bound, swept at gbcli's every-instruction stop test"]
fn prerelease_rv144_a_full_budget_drain_always_ends_in_vblank() {
    never_after(
        "r144budgetsweep",
        &full_budget(150),
        0,
        1200,
        LATE_DRAIN,
        Some(pre_release_wall_guard()),
    );
}

/// A `cell 16` group over B: thirteen settiles at tick 2 queue a header
/// and 26 two-byte entries, 8 + 26 × 7 = 190, so the drain stops before
/// the last entries. The interpreter queues a cell's top row first
/// (ldh-interp assets.rs ▸ queue_cell: `for r in 0..tiles`), so at the
/// boundary where the backlog shows, the cell the stop splits, (3, 1)
/// (8 + 23 × 7 = 169 drained), has its top row new and its bottom row old.
/// The oracle's trace carries the backlog but no cell, and
/// cell16_settile.rs reads the cells only after every drain, so a
/// MapSetTile16 queuing the bottom row first agreed everywhere.
const CELL16_OVER_B: &str = r#"game Rv144Cell16Rows { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 16 ram legend { '.': empty, 'o': coin } """
........
........
"""
var n: u8 = 0
scene Level allow tear {
  map lv
  every frame {
    n += 1
    if n == 2 {
      settile(lv, 0, 0, t.coin)
      settile(lv, 1, 0, t.coin)
      settile(lv, 2, 0, t.coin)
      settile(lv, 3, 0, t.coin)
      settile(lv, 4, 0, t.coin)
      settile(lv, 5, 0, t.coin)
      settile(lv, 6, 0, t.coin)
      settile(lv, 7, 0, t.coin)
      settile(lv, 0, 1, t.coin)
      settile(lv, 1, 1, t.coin)
      settile(lv, 2, 1, t.coin)
      settile(lv, 3, 1, t.coin)
      settile(lv, 4, 1, t.coin)
    }
  }
}
start Level
"#;

#[test]
fn rv144_a_cell16_settile_cut_by_the_budget_shows_its_top_row() {
    let name = "r144cell16rows";
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        return;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), CELL16_OVER_B)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = i64::from(lir.maps[0].first_tile);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("rv144", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let at = 0x9800 + 64 + 2 * 3;
    let reads: Vec<String> = std::iter::once("u16[hBacklog]".to_owned())
        .chain([at, at + 1, at + 32, at + 33].map(|a| format!("u8[${a:04X}]")))
        .collect();
    for k in 1..8u16 {
        let made = serve
            .call(Op::Run(RunArgs {
                until: Some(format!("u16[wTicks] == {k}")),
                frames: Some(60),
                read: reads.clone(),
                ..RunArgs::default()
            }))
            .expect("runs to the boundary");
        let v: Vec<i64> = made
            .reads
            .expect("reads")
            .into_iter()
            .map(|r| r.value.expect("a value"))
            .collect();
        if v[0] == 0 {
            continue;
        }
        let (coin, empty) = (first + 4, first);
        assert_eq!(
            &v[1..],
            &[coin, coin + 1, empty + 2, empty + 3],
            "tick {k}, backlog {}: cell (3, 1)'s top row drawn, its bottom row pending",
            v[0]
        );
        return;
    }
    panic!("no boundary showed the backlog");
}
