//! Review rv158's probes of b9f08e7a and 1f491b34 (leaf euQLVc): the ROM
//! against the interpreter tick by tick on the paths those commits made.
//!
//! - fold ▸ chain (06 Revision 610) on real lowered code: chains of
//!   constant adds and subtracts on `i8`, `i16`, `px`, `fx` and `u32`
//!   vars, an actor's fields (Base places) and `let` temporaries, with
//!   negative constants and signed values crossing zero.
//! - StreamGather/StreamLog's first tile added as each cell is read
//!   (Errata 92) and ColumnRec (Errata 89) on an `edits` map ringed on
//!   both axes, so columns wrap the hardware map and logged cells sit on
//!   both sides of the wrap; and rows through StreamLog on a tall map
//!   scrolled down.

use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, program, streams_as_the_interpreter};

const CHAINS: &str = r#"game Chains { target: dmg, edition: 1 }
var t: u16 = 0
var a: i8 = -60
var b: i16 = -300
var c: px = -20
var f: fx = -2.5
var w: u32 = 70000
var d8: i8 = 0
var d16: i16 = 0
var dpx: px = 0
var dfx: fx = 0
var d32: u32 = 0
actor Mover 8x8 {
  x: px = 10
  y: i16 = 0
  k: i8 = -3
  every frame {
    x = x + 3 - 1 - 1
    y = y - 7 + 2 + 1
    k = k + 5 - 9
    if x > 120 { x = x - 200 + 10 }
    if y < -200 { y = y + 300 - 1 }
    if k < -100 { k = k + 100 + 90 }
  }
}
scene Play {
  every frame {
    t += 1
    a = a + 3 - 1
    if a > 100 { a = a - 120 - 30 }
    b = b + 40 - 13 + 1
    if b > 2000 { b = b - 4000 + 1 }
    c = c + 1.5 - 0.25
    if c > 60 { c = c - 100 }
    f = f + 0.75 - 0.5
    if f > 10 { f = f - 20 + 0.5 }
    w = w + 70000 - 69999
    let s = a + 2
    d8 = s - 5
    let r = b - 7
    d16 = r + 1 - 3
    dpx = c + 12 - 1
    dfx = f - 1 + 0.25
    d32 = w - 1 + 5
  }
  spawn Mover()
  wait 9999
}
start Play
"#;

#[test]
fn rv158_constant_chains_agree_with_the_interpreter() {
    must_agree("rv158-chains", CHAINS, &ticks(200));
}

/// A 64 × 40 `edits` map, ringed on both axes: settiles in the ring and
/// past it on rows 2, 33 and 38 (the last two past the hardware map's 32
/// rows, so their columns wrap it), then the camera right and down and
/// back, so logged cells come in through columns and rows.
const EDITS_BOTH: &str = "var t: u16 = 0
var k: ts.Tile = ts.a
scene Level {
  map big
  every frame {
    t += 1
    if t == 2 {
      settile(big, 40, 2, ts.d)
      settile(big, 41, 33, ts.c)
      settile(big, 3, 38, ts.b)
      settile(big, 45, 38, ts.d)
    }
    if t > 5 && t <= 50 { camera.x += 4 }
    if t > 50 && t <= 90 { camera.y += 2 }
    if t == 95 { settile(big, 2, 39, ts.c) }
    if t > 95 && t <= 140 { camera.x -= 4 }
    if t > 140 && t <= 180 { camera.y -= 2 }
    k = tile_at(big, 41, 33)
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: a few seconds; streamer.rs's warm cases keep the column path warm"]
fn prerelease_rv158_an_edits_map_ringed_on_both_axes_streams_its_log() {
    let src = program(64, 40, "edits 8", EDITS_BOTH);
    let at = every(10, 190, &[3, 51, 52, 91, 96, 141, 189]);
    streams_as_the_interpreter("rv158-edits-both", &src, 190, &at);
}
