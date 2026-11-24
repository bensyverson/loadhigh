//! Review rv264's probes of commit 64eafca1 (canvases on the cartridge):
//! each program is lowered, built through gbcli and compared with the
//! interpreter tick by tick. F1 and F2 are fixed (leaf GIlcAG) and stay
//! as regressions; F4's two probes are canvas_rom.rs's backlog and cursor
//! tests; F3 is fixed (leaf 3THajO) and stays as a regression; F5 is
//! filed, not built, and stays red under `#[ignore]`.

use crate::rv114_probes::{must_agree, ticks};

/// F1: a canvas one scene names whose handle another scene draws through
/// a `var`. It was placed in A's arm of the union, so on the ROM pad's
/// buffer was B's `mine`, which B's start cleared and B's `fill(h)`
/// overwrote (k, j, mine.sum diverged). A stored handle makes it program
/// state now (04 §7 ▸ Canvases, Revision 1660).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv264_a_handle_drawn_in_a_scene_that_does_not_name_it() {
    must_agree(
        "rv264-foreign",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
canvas mine 16x16
var h: canvas = pad
var k: u8 = 9
var j: u8 = 9
scene A {
  h = pad
  plot(pad, 0, 0, 3)
  wait 1
  goto B
}
scene B {
  k = ink_at(h, 0, 0)
  fill(h, 2)
  j = ink_at(mine, 5, 5)
  loop { yield }
}
start A
",
        &ticks(6),
    );
}

/// F2: the tick that arms a cut lands unbudgeted. 64 tiles queued with
/// the LCD still on fill the ring; the VBlank that turns the LCD off
/// clears hCutPending, and CvRoom read a budgeted room and stopped, so
/// tiles stayed dirty that the interpreter landed (dirty, q diverged);
/// CvRoom tests hLcdOff too now.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv264_a_canvas_dirtied_in_a_cuts_armed_tick() {
    must_agree("rv264-armed", &armed(64), &ticks(10));
}

/// F2's control: 16 tiles fit the ring, and the two agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv264_a_canvas_dirtied_in_a_cuts_armed_tick_control() {
    must_agree("rv264-armed-small", &armed(32), &ticks(10));
}

fn armed(side: u8) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
canvas pad {side}x{side}
var p: bool = false
var q: bool = false
scene S {{
  blit(pad, 0, 0)
  wait 2
  fill(pad, 2)
  p = pad.pending
  cut {{
    q = pad.pending
    plot(pad, 0, 0, 1)
  }}
  every frame {{ p = pad.pending }}
  loop {{ yield }}
}}
start S
"
    )
}

/// F3: a full-width line and a scan of it in the first tick of a 248x8
/// canvas: tick 0 took about 21 frames on the ROM (pixel-by-pixel draws
/// with a multiply loop per pixel), past the oracle's boundary, so the
/// run failed as `budget_exhausted … never held` though nothing hung.
/// canvas.asm draws and scans a byte at a time now (leaf 3THajO).
#[test]
fn rv264_a_wide_line_and_extent_in_the_first_tick() {
    must_agree(
        "rv264-wide-first",
        "game G { target: dmg, edition: 1 }
canvas pad 248x8
var a: u8 = 9
scene S {
  hline(pad, 0, 255, 0, 3)
  a = extent(pad, 0, 0, 1)
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// F5: an array element's handle needs a temporary, which the lowering
/// refuses (`a canvas handle held in a temporary`), undocumented.
#[test]
#[ignore = "rv264 F5: filed, not built"]
fn rv264_a_handle_read_from_an_array() {
    must_agree(
        "rv264-array",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
canvas other 8x8
var pens: canvas[2] = [pad, other]
var a: u8 = 9
scene S {
  plot(pens[1], 3, 3, 1)
  a = ink_at(pens[0], 0, 0)
  loop { yield }
}
start S
",
        &ticks(3),
    );
}
