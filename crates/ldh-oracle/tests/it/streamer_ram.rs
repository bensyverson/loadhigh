//! Leaf MbIu2X (question 80 (4); 04 §7 ▸ What a map write does): the
//! camera streamer draws a `ram` map's lines from its shadow, so a
//! generated floor larger than the hardware map is held in the 32 by 32
//! ring and scrolls with the camera. The ROM's gather reads a map through
//! its row table, which a `ram` map points at its shadow; `settile` of a
//! cell writes the shadow and queues the cell only while the ring holds
//! it, at its ring cell. Each program is compared with the interpreter by
//! trace and by the hardware tile map's bytes (streamer.rs).

use crate::handle_maps::handle_settiles;
use crate::streamer::{every, program, streams_as_the_interpreter};

/// A 64 × 18 `ram` map scrolled right at 3 px a tick to its end, then back
/// at 5.
const WIDE_SCROLL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 125 { camera.x += 3 } else { camera.x -= 5 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wide_ram_map_streams_its_columns_from_its_shadow() {
    let src = program(64, 18, "ram", WIDE_SCROLL);
    streams_as_the_interpreter("ramwide", &src, 210, &every(15, 210, &[1, 2, 3, 124, 126]));
}

/// A 40 × 40 `ram` map scrolled diagonally and back: rows wrap the
/// hardware row (two runs) and 32-row columns split over ticks.
const BOTH_SCROLL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 70 {
      camera.x += 2
      camera.y += 3
    } else if t <= 140 {
      camera.x -= 3
      camera.y -= 2
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ram_map_wide_and_tall_streams_both_axes_from_its_shadow() {
    let src = program(40, 40, "ram", BOTH_SCROLL);
    streams_as_the_interpreter("ramboth", &src, 150, &every(10, 150, &[1, 2, 71, 141]));
}

/// A 20 × 64 `ram` map scrolled down and back: a row is a run of
/// consecutive shadow bytes.
const TALL_SCROLL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 80 { camera.y += 5 } else { camera.y -= 5 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_tall_ram_map_streams_its_rows_from_its_shadow() {
    let src = program(20, 64, "ram", TALL_SCROLL);
    streams_as_the_interpreter("ramtall", &src, 165, &every(15, 165, &[1, 2, 81]));
}

/// Cells written as a generator would, in the start body, far outside the
/// ring and inside it, then while the camera runs: one in the ring (queued
/// at its ring cell), one the ring will hold, one it has left, a cell
/// rewritten, and a read back by `tile_at`.
const WRITES: &str = "var t: u16 = 0
var k50: ts.Tile = ts.a
var k3: ts.Tile = ts.a
scene Level {
  map big
  settile(big, 50, 3, ts.d)
  settile(big, 60, 9, ts.c)
  settile(big, 2, 4, ts.d)
  every frame {
    t += 1
    if t <= 46 { camera.x += 8 }
    if t == 20 {
      settile(big, 20, 5, ts.d)
      settile(big, 1, 6, ts.b)
    }
    if t == 30 { settile(big, 56, 7, ts.a) }
    if t == 40 { settile(big, 50, 3, ts.a) }
    if t > 46 && t <= 92 { camera.x -= 8 }
    if t == 60 { settile(big, 2, 4, ts.a) }
    k50 = tile_at(big, 50, 3)
    k3 = tile_at(big, 3, 2)
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_cells_written_inside_and_outside_the_ring_are_drawn_from_the_shadow() {
    let src = program(64, 18, "ram", WRITES);
    streams_as_the_interpreter(
        "ramwrites",
        &src,
        100,
        &every(5, 100, &[1, 2, 3, 21, 31, 41, 61]),
    );
}

/// The same writes through a handle, a `map` parameter of a `proc`: the
/// ROM looks the map's storage up by its handle and takes the streamed
/// routine for a `ram` map the camera streams.
const HANDLE: &str = "map other cell 8 edits 2 legend { 'a': a, 'b': b } \"\"\"
ab
\"\"\"
var t: u16 = 0
proc put(m: map, cx: i16, cy: i16, k: ts.Tile) {
  var n: u8 = 0
  repeat 1 {
    settile(m, cx, cy, k)
    n += 1
  }
}
scene Level {
  map big
  put(big, 50, 3, ts.d)
  put(other, 1, 0, ts.c)
  every frame {
    t += 1
    if t <= 46 { camera.x += 8 }
    if t == 20 { put(big, 20, 5, ts.d) }
    if t == 30 { put(big, 56, 7, ts.b) }
    if t > 46 && t <= 92 { camera.x -= 8 }
  }
  wait 9999
}
start Level
";

#[test]
fn a_handle_writes_a_streamed_ram_map_as_the_interpreter() {
    let src = program(64, 18, "ram", HANDLE);
    assert!(
        handle_settiles("ramhandleops", &src) > 0,
        "the map stays a value"
    );
    streams_as_the_interpreter("ramhandle", &src, 100, &every(10, 100, &[1, 2, 21, 31]));
}

/// A scene showing a streamed `ram` map starts again: its shadow is its
/// data once more (what the program wrote is gone) and its ring starts at
/// the map's first cells, as the interpreter's scene start has it.
const RESTART: &str = "var t: u16 = 0
var k50: ts.Tile = ts.a
scene Level {
  map big
  every frame {
    t += 1
    if t == 2 { settile(big, 50, 3, ts.d) }
    if t > 4 && t <= 30 { camera.x += 8 }
    if t == 40 { goto Away }
    k50 = tile_at(big, 50, 3)
  }
  wait 9999
}
scene Away {
  every frame {
    t += 1
    if t == 44 {
      t = 0
      goto Level
    }
  }
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_start_reloads_a_streamed_ram_maps_shadow_and_restarts_its_ring() {
    let src = program(64, 18, "ram", RESTART);
    streams_as_the_interpreter(
        "ramrestart",
        &src,
        110,
        &every(8, 110, &[3, 41, 45, 46, 47, 60]),
    );
}
