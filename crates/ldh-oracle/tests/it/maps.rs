//! Leaf nKrsTG: a map's cells read by `props_at` and `tile_at` (05 ▸
//! std.platformer ▸ The one map read), a map as a value (its handle) and
//! as a `fn`'s parameter, as std.platformer's `solid_at(m: map, …)` takes
//! it. Every cell of the map and a ring of cells off it on each side is
//! probed once, so 05's off-map rules are compared: a column off the map
//! is `solid`, a row off it (its column in range) has no properties.
//! Built through gbcli and compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const MAPS: &str = r#"game Maps { target: dmg, edition: 1 }
tiles tt (empty, wall, ledge, spike)
tileprops tt { solid: [wall], oneway: [ledge], hazard: [spike, ledge] }
map m cell 8 legend { '.': empty, '#': wall, '=': ledge, '^': spike } """
#....#
#.==.#
#^^..#
######
"""
map n cell 8 legend { '.': empty, '#': wall } """
.#
#.
"""
var cx: i16 = -2
var cy: i16 = -1
var solid: bool = false
var oneway: bool = false
var hazard: bool = false
var by_fn: bool = false
var other: bool = false
var wall: bool = false
var ledge: bool = false
fn solid_in(level: map, x: i16, y: i16) -> bool {
  return props_at(level, x, y).solid
}
scene S {
  every frame {
    let p = props_at(m, cx, cy)
    solid = p.solid
    oneway = p.oneway
    hazard = props_at(m, cx, cy).hazard
    by_fn = solid_in(m, cx, cy)
    other = solid_in(n, cx, cy)
    wall = false
    ledge = false
    if cx >= 0 && cx < 6 && cy >= 0 && cy < 4 {
      wall = tile_at(m, cx, cy) == tt.wall
      ledge = tile_at(m, cx, cy) == tt.ledge
    }
    cx += 1
    if cx > 7 {
      cx = -2
      cy += 1
    }
  }
  loop { yield }
}
start S
"#;

/// Ten columns by six rows of probes, -2 to 7 by -1 to 4: the map's 24
/// cells and every off-map case.
#[test]
fn props_at_and_tile_at_agree_with_the_interpreter() {
    must_agree("maps", MAPS, &ticks(61));
}

const SHOWN: &str = r#"game Shown { target: dmg, edition: 1 }
tiles tt (empty, wall, coin)
tileprops tt { solid: [wall], pickup: [coin] }
map lv cell 8 ram legend {
  '.': empty, '#': wall, 'o': coin,
  '@': empty spawn Hero, 'w': coin spawn Walker in walkers,
} """
#.....#
#@.o.w#
#.w.w.#
#######
"""
var probes: u8 = 0
var under: bool = false
var starts: u8 = 0
actor Hero 8x8 {
  steps: u8 = 0
  every frame {
    steps += 1
    pos.x += 1
  }
}
actor Walker 8x8 {
  dir: i8 = 1
  every frame {
    if props_at(lv, 5, 1).pickup { dir = -1 }
    pos.y += 0.5
  }
}
pool walkers: Walker[2]
scene Level {
  map lv
  n: u8 = 0
  starts += 1
  loop {
    n += 1
    under = props_at(lv, 2, 2).pickup
    if n == 20 { goto Away }
    yield
  }
}
scene Away {
  wait 5
  goto Level
}
start Level
"#;

/// A scene's `map`: its `ram` shadow loaded, read through `props_at`, and
/// traced cell by cell; its legend spawns (a single actor, and a pool of
/// two filled by three, the third making none) live in its first tick at
/// their cells; and all of it again after a scene away and back.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scenes_map_and_legend_spawns_agree_with_the_interpreter() {
    must_agree("shown", SHOWN, &ticks(60));
}

const SETTILE: &str = r#"game Settile { target: dmg, edition: 1 }
tiles tt (empty, wall, coin, door, open)
tileprops tt { solid: [wall, door], pickup: [coin] }
map lv cell 8 ram legend { '.': empty, '#': wall, 'o': coin, 'D': door } """
#o..o#
#....D
#o..o#
######
"""
var n: u8 = 0
var picked: u8 = 0
var solid: bool = true
scene Level {
  map lv
  settile(lv, 2, 1, tt.coin)
  loop {
    n += 1
    if n == 3 || n == 6 || n == 9 || n == 12 {
      let c: i16 = if picked == 0 || picked == 2 { 1 } else { 4 }
      let r: i16 = if picked < 2 { 0 } else { 2 }
      settile(lv, c, r, tt.empty)
      picked += 1
    }
    if n == 14 {
      settile(lv, 5, 1, tt.open)
      settile(lv, 0, 3, tt.coin)
    }
    solid = props_at(lv, 5, 1).solid
    if n == 20 { goto Away }
    yield
  }
}
scene Away {
  wait 3
  goto Level
}
start Level
"#;

/// `settile` (K10, patterns.md Errata 23): the shadow cell, traced, read
/// back through `props_at`, and one byte on the visible lane per call, at
/// the scene's display-off first tick and after; the shadow reloaded at
/// the scene's next start. `display` is compared too, but writes this few
/// never back the lane up, so it would not see a wrong charge.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_settile_agrees_with_the_interpreter() {
    must_agree("settile", SETTILE, &ticks(50));
}
