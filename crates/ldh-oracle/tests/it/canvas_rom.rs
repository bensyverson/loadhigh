//! Canvases on the cartridge agree with the interpreter (04 §7 ▸
//! Canvases; 06 ▸ Memory layout ▸ Canvases; leaf rGCEBO): each record's
//! `canvases.<name>.sum` and `.dirty`, read from the ROM's buffer and
//! dirty bits, and the vars the reading built-ins fill, tick by tick.

use crate::rv114_probes::{must_agree, ticks};

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_plot_and_ink_at_agree() {
    must_agree(
        "canvas-plot",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
var was: u8 = 9
var got: u8 = 0
var far: u8 = 0
scene S {
  was = ink_at(pad, 9, 3)
  plot(pad, 9, 3, 2)
  got = ink_at(pad, 9, 3)
  plot(pad, 15, 15, 3)
  far = ink_at(pad, 15, 15)
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_hline_vline_fill_and_clipping_agree() {
    must_agree(
        "canvas-lines",
        "game G { target: dmg, edition: 1 }
canvas pad 24x16
scene S {
  fill(pad, 1)
  hline(pad, 2, 5, 7, 3)
  vline(pad, 12, 9, 10, 2)
  hline(pad, 6, 5, 0, 0)
  vline(pad, 0, 4, 3, 0)
  plot(pad, 24, 0, 3)
  plot(pad, 0, 200, 3)
  hline(pad, 14, 40, 15, 2)
  vline(pad, 23, 14, 255, 1)
  hline(pad, 3, 9, 16, 3)
  wait 1
  fill(pad, 2)
  wait 1
  fill(pad, 0)
  loop { yield }
}
start S
",
        &ticks(5),
    );
}

#[test]
fn extent_agrees_each_way() {
    must_agree(
        "canvas-extent",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
var r: u8 = 0
var l: u8 = 0
var edge: u8 = 0
var lone: u8 = 0
var wall: u8 = 0
scene S {
  hline(pad, 3, 9, 4, 1)
  r = extent(pad, 5, 4, 1)
  l = extent(pad, 5, 4, -1)
  edge = extent(pad, 10, 4, 1)
  lone = extent(pad, 9, 4, 1)
  wall = extent(pad, 2, 4, -1)
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_trickle_agrees_tick_by_tick() {
    // 192 tiles at 7 a tick with nothing else written: dirty counts down
    // over 28 ticks, `pending` with it.
    must_agree(
        "canvas-trickle",
        "game G { target: dmg, edition: 1 }
canvas pad 128x96
var busy: bool = false
scene S {
  blit(pad, 2, 1)
  wait 1
  fill(pad, 2)
  plot(pad, 127, 95, 1)
  busy = pad.pending
  every frame { busy = pad.pending }
  loop { yield }
}
start S
",
        &ticks(34),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_drawing_through_a_handle_agrees() {
    must_agree(
        "canvas-handle",
        "game G { target: dmg, edition: 1 }
canvas pad 32x16
canvas other 8x8
var w: u8 = 0
var h: u8 = 0
var k: u8 = 0
proc dot(c: canvas, x: u8, y: u8, ink: u8) {
  plot(c, x, y, ink)
  hline(c, 0, x, y +| 1, ink)
}
fn sides(c: canvas) -> u8 { return c.width +| c.height }
scene S {
  dot(pad, 20, 3, 3)
  dot(other, 7, 7, 1)
  w = sides(pad)
  h = sides(other)
  k = ink_at(pad, 20, 3)
  loop { yield }
}
start S
",
        &ticks(3),
    );
}

/// A `goto`'s new scene trickles its canvases from its own first tick,
/// not in the `goto`'s tick (04 §7 Rev 1624; canvas.asm ▸ wCvFresh).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scenes_own_canvas_is_ink_0_again_at_each_start() {
    must_agree(
        "canvas-own",
        "game G { target: dmg, edition: 1 }
canvas pad 16x16
var starts: u8 = 0
var seen: u8 = 9
scene S {
  seen = ink_at(pad, 0, 0)
  plot(pad, 0, 0, 3)
  starts += 1
  wait 1
  if starts < 3 { goto S }
  goto T
}
scene T {
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_lands_every_dirty_tile_when_its_body_ends() {
    // A small canvas: a cut's body keeps the LCD off for as long as it
    // takes, and the oracle gives a boundary 120 frames (10 before leaf ld7Mtd) (gotchas: a long
    // cut body fails as a hang).
    must_agree(
        "canvas-cut",
        "game G { target: dmg, edition: 1 }
canvas pad 64x32
scene S {
  wait 2
  cut {
    fill(pad, 3)
  }
  loop { yield }
}
start S
",
        &ticks(6),
    );
}

/// The trickle counts what still waits from earlier ticks (04 §7 ▸
/// Canvases, Revision 1624): a backlog from `allow tear` groups while a
/// canvas is dirty. Review rv264 F4: red when CvRoom ignores hBacklog.
#[test]
fn the_trickle_waits_behind_a_torn_backlog() {
    let long = "x".repeat(60);
    let texts: String = (0..3)
        .map(|r| format!("    text \"{long}\" at (0, {r})\n"))
        .collect();
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
canvas pad 64x32
var p: bool = false
scene S {{
  wait 1
  fill(pad, 2)
  allow tear {{
{texts}  }}
  every frame {{ p = pad.pending }}
  wait 1
  plot(pad, 3, 3, 1)
  allow tear {{
{texts}  }}
  loop {{ yield }}
}}
start S
"
    );
    must_agree("canvas-backlog", &src, &ticks(16));
}

/// The trickle's cursor moves past each tile it lands, so a fill on a
/// partly dirty canvas, the same ink again, and tiles dirtied mid-way
/// land in tile order from the tile after the last (04 §7 ▸ Canvases).
/// Review rv264 F4: red when the cursor stays at tile 0.
#[test]
fn the_trickles_cursor_moves_past_each_tile_it_lands() {
    must_agree(
        "canvas-cursor",
        "game G { target: dmg, edition: 1 }
canvas pad 64x64
scene S {
  wait 2
  hline(pad, 0, 63, 3, 2)
  vline(pad, 9, 0, 63, 2)
  fill(pad, 0)
  wait 1
  fill(pad, 2)
  wait 1
  fill(pad, 2)
  plot(pad, 0, 0, 2)
  plot(pad, 1, 0, 1)
  fill(pad, 2)
  loop { yield }
}
start S
",
        &ticks(16),
    );
}
