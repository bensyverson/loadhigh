//! Leaf nKrsTG, Sokoban's maps: a scene's `map` chosen at its start from
//! a top-level array of maps by a `var` (`map LEVELS[level_no]`, 04 §7 ▸
//! Scene start), `cell 16` maps (each cell two tiles by two; a legend
//! spawn's `pos` 16 pixels a cell), a legend spawn of a kind with std.grid's
//! `cell: Cell` (the cell's column and row, ldh-interp legend.rs ▸
//! legend_cell), and the scene's map as a value (`map`, `Level.map`) read
//! by `tile_at` and `props_at`. Built through gbcli and compared with the
//! interpreter.

use crate::rv114_probes::{must_agree, ticks};

const CHOSEN: &str = r#"game Chosen { target: dmg, edition: 1 }
use std.grid { Cell }
tiles cells (wall, floor, target)
tileprops cells { solid: [wall] }
map m1 cell 16 ram legend {
  '#': wall, '.': target, ' ': floor, '$': floor spawn Crate in crates,
  '*': target spawn Crate in crates, '@': floor spawn Hero,
} """
#####
#@$.#
#####
"""
map m2 cell 16 ram legend {
  '#': wall, '.': target, ' ': floor, '$': floor spawn Crate in crates,
  '*': target spawn Crate in crates, '@': floor spawn Hero,
} """
######
# $@ #
#.* $#
######
"""
let LEVELS: map[2] = [m1, m2]
var lv: u8 = 0
var under: bool = false
var east: bool = false
var solid_n: bool = false
var starts: u8 = 0
actor Hero 16x16 {
  cell: Cell = Cell(x: 0, y: 0)
}
actor Crate 16x16 {
  cell: Cell = Cell(x: 0, y: 0)
  every frame { pos.x += 1 }
}
pool crates: Crate[3]
fn on_target(c: Cell) -> bool { return tile_at(Level.map, c.x, c.y) == cells.target }
scene Level {
  map LEVELS[lv]
  n: u8 = 0
  starts += 1
  every frame {
    if Hero.alive {
      under = on_target(Hero.cell)
      east = tile_at(map, Hero.cell.x + 1, Hero.cell.y) == cells.target
      solid_n = props_at(Level.map, Hero.cell.x, Hero.cell.y - 1).solid
    }
  }
  loop {
    n += 1
    if n == 4 {
      lv = 1 - lv
      goto Level
    }
    yield
  }
}
start Level
"#;

/// Two `cell 16` maps chosen in turn by `lv` at each start of one scene:
/// each start's legend spawns (a single `Hero` and a pool of three crates,
/// each with its `cell`), and reads of the chosen map through `map`,
/// `Level.map` and a `fn`'s `tile_at`.
#[test]
fn a_scene_map_chosen_by_a_var_agrees_with_the_interpreter() {
    must_agree("chosen", CHOSEN, &ticks(24));
}
