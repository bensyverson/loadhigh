//! Leaf cPfWXB: a `ram` map one scene names and another chooses (`map
//! LEVELS[n]`). Its shadow lives with the `var`s, and a choosing scene's
//! start loads every one of its options' shadows, as the interpreter's
//! start leaves each map its data (04 §7 ▸ A scene resets itself at every
//! start). Each program is compared with the interpreter by trace, whose
//! `maps` cells are read in every showing and choosing scene, and by the
//! hardware tile map's bytes (streamer.rs).

use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, program, streams_as_the_interpreter};

/// `one` and `two` are each named by a scene and both chosen by `Play`,
/// which reads and writes the chosen one through `map`, by name through a
/// `map` parameter and in a field default, and reads the other by name.
fn levels(cell: &str) -> String {
    format!(
        r#"game Chosen {{ target: dmg, edition: 1 }}
tiles t (empty, coin, wall)
tileprops t {{ solid: [wall] }}
map one {cell} ram legend {{ '.': empty, 'o': coin, '#': wall }} """
o.#.o...
....o..#
########
"""
map two {cell} ram legend {{ '.': empty, 'o': coin, '#': wall }} """
.o.o.o..
##......
..######
"""
let LEVELS: map[2] = [one, two]
var level: u8 = 0
var n: u8 = 0
var a: t.Tile = t.empty
var b: t.Tile = t.empty
var c: t.Tile = t.empty
var wrote: t.Tile = t.empty
var marked: t.Tile = t.empty
var solid: bool = false
proc mark(m: map, x: i16) {{
  var row: i16 = 1
  repeat 1 {{
    settile(m, x, row, t.wall)
    repaint(m, x, row)
    row += 1
  }}
}}
fn corner(m: map) -> t.Tile {{
  return tile_at(m, 0, 0)
}}
scene Title {{
  map one
  every frame {{
    a = tile_at(one, 1, 0)
    n +%= 1
  }}
  wait 2
  settile(one, 1, 0, t.wall)
  wait 2
  goto Play
}}
scene Play {{
  map LEVELS[level]
  at_start: t.Tile = tile_at(two, 1, 0)
  every frame {{
    a = tile_at(map, 1, 0)
    b = corner(map)
    c = tile_at(one, 0, 0)
    solid = props_at(map, 0, 2).solid
    wrote = tile_at(map, 0, 0)
    marked = tile_at(map, 3, 1)
    if at_start == t.coin {{ n +%= 1 }}
  }}
  wait 3
  settile(map, 0, 0, t.wall)
  mark(map, 3)
  wait 4
  level = 1 - level
  goto Other
}}
scene Other {{
  map two
  every frame {{
    b = tile_at(two, 1, 0)
    n +%= 1
  }}
  wait 2
  settile(two, 1, 0, t.wall)
  wait 2
  if level == 1 {{ goto Title }}
  goto Play seamless
}}
start Title
"#
    )
}

#[test]
fn a_ram_map_one_scene_names_and_another_chooses_agrees() {
    streams_as_the_interpreter(
        "chosen8",
        &levels("cell 8"),
        80,
        &every(4, 80, &[1, 2, 5, 8, 9]),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_ram_map_named_and_chosen_agrees() {
    crate::streamer_cell16::streams_as_the_interpreter(
        "chosen16",
        &levels("cell 16"),
        80,
        &every(4, 80, &[1, 2, 5, 8, 9]),
    );
}

/// One option is named elsewhere and one only chosen, which stays read
/// from ROM; an actor in the choosing scene reads the chosen one, which a
/// scene naming the other wrote.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_choice_of_a_named_ram_map_and_an_unnamed_one_agrees() {
    let src = r#"game Mixed { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o.o.
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.#.#
"""
let LEVELS: map[3] = [two, one, one]
var level: u8 = 0
var a: t.Tile = t.empty
var b: t.Tile = t.empty
actor Peek 8x8 {
  every frame { a = tile_at(Play.map, 1, 0) }
}
pool peeks: Peek[1]
scene Title {
  map one
  every frame { b = tile_at(one, 0, 0) }
  wait 2
  settile(one, 0, 0, t.wall)
  settile(one, 1, 0, t.coin)
  wait 2
  goto Play
}
scene Play {
  map LEVELS[level]
  spawn Peek() in peeks
  every frame { b = tile_at(one, 0, 0) }
  wait 5
  level += 1
  if level == 3 { level = 0 }
  goto Title
}
start Title
"#;
    streams_as_the_interpreter("chosen-mixed", src, 40, &every(3, 40, &[1, 4, 5]));
}

/// A named and chosen `ram` map larger than the screen, streamed as a ring
/// and drawn again from the shadow the choosing scene loads.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_ram_map_named_and_chosen_agrees() {
    let src = program(
        64,
        18,
        "ram",
        "let LEVELS: map[1] = [big]
var t: u16 = 0
var k50: ts.Tile = ts.a
scene One {
  map big
  settile(big, 50, 3, ts.d)
  every frame {
    t += 1
    if t <= 30 { camera.x += 8 }
    k50 = tile_at(big, 50, 3)
    if t == 40 {
      t = 0
      goto Two
    }
  }
  wait 9999
}
scene Two {
  map LEVELS[0]
  settile(map, 45, 2, ts.c)
  every frame {
    t += 1
    if t <= 50 { camera.x += 8 }
    k50 = tile_at(map, 50, 3)
    if t == 60 {
      t = 0
      goto One
    }
  }
  wait 9999
}
start One
",
    );
    streams_as_the_interpreter(
        "chosen-stream",
        &src,
        130,
        &every(8, 130, &[11, 41, 42, 101]),
    );
}

/// A computed field default of a choosing scene reads options other scenes
/// wrote: their data, loaded before the defaults run.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_computed_start_of_a_choosing_scene_reads_each_option_as_its_data() {
    let src = r#"game ChosenDefault { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map one cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
o...
"""
map two cell 8 ram legend { '.': empty, 'o': coin, '#': wall } """
.o..
"""
let LEVELS: map[2] = [one, two]
var level: u8 = 1
var a: t.Tile = t.empty
var b: t.Tile = t.empty
scene Title {
  map one
  wait 2
  settile(one, 0, 0, t.wall)
  goto Other
}
scene Other {
  map two
  settile(two, 1, 0, t.wall)
  wait 2
  goto Play
}
scene Play {
  map LEVELS[level]
  x: t.Tile = tile_at(one, 0, 0)
  y: t.Tile = tile_at(two, 1, 0)
  every frame {
    a = x
    b = y
  }
  wait 4
  level = 1 - level
  goto Title
}
start Title
"#;
    must_agree("chosen-default", src, &ticks(30));
}
