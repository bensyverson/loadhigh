//! Leaf av7bXi, item 3: `std.bigsprite`'s tasks pass the actor's own `self`
//! (`bigsprite.stride(self, level, cell)`), which the backend refused as "a
//! use of `self`". The same program, with the picture and tiles the RPG
//! example draws, builds, and the ROM and the interpreter agree on its
//! test. Leaf DDhKVq: it builds over each map `std.bigsprite` is meant
//! for, the module's own 16-pixel cells included: an `edits` map of
//! 16-pixel cells, and a `ram` one (the help page's example), whose
//! `repaint` goes through a map handle. The build needs gbcli: without
//! one the case says so and passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const GAME: &str = r#"game Lair { target: dmg, edition: 1 }
use std.grid { Cell }
use std.bigsprite { Big }
tiles world_tiles (wall, water, floor, grass, inn, save_crystal, town_floor)
map lair MAP tiles world_tiles legend { '#': wall, '.': floor } """
##########
#........#
#........#
#........#
#........#
#........#
#........#
#........#
##########
"""
picture ogre_idle 48x48 from "assets/bg/golem.png"
actor Ogre: Big 48x48 {
  cell: Cell = Cell(x: 4, y: 1)
  wide: u8 = 3
  tall: u8 = 3
  art: picture = ogre_idle
  shown: bool = false
  loop {
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 2))
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 1))
  }
}
scene Hall {
  map lair
  let o = spawn Ogre(pos: (64, 16)) else { goto Hall }
  bigsprite.show(o)
  loop { yield }
}
start Hall
test T "the ogre is shown, strides to the next cell and back" in Hall {
  tick 2
  expect Ogre.shown
  expect Ogre.cell.y == 1
  tick 92
  expect within 3: Ogre.cell.y == 2
  expect Ogre.pos.y == 32
  tick 100
  expect within 3: Ogre.cell.y == 1
  expect Ogre.pos.y == 16
}
"#;

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("bigsprite-build")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    for sub in ["bg", "tiles"] {
        fs::create_dir_all(dir.join("assets").join(sub)).unwrap();
    }
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rpg/assets");
    for file in ["bg/golem.png", "tiles/world_tiles.png"] {
        fs::copy(art.join(file), dir.join("assets").join(file)).unwrap();
    }
    fs::write(dir.join("g.ldh"), game).unwrap();
    dir
}

/// Builds `GAME` over `map` (a `map lair` declaration's cell size and
/// storage) and runs its test on the interpreter and the ROM.
fn agrees_on_both(name: &str, map: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch(name, &GAME.replace("MAP", map));
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.starts_with(
            "T pass \"the ogre is shown, strides to the next cell and back\"\n  interp: pass, rom: pass\n"
        ),
        "{text}"
    );
}

#[test]
fn a_bigsprite_that_strides_builds_and_agrees_on_both() {
    agrees_on_both("cell8-edits", "cell 8 edits 16");
}

/// The module's own cells: 16 pixels, over an `edits` log (leaf DDhKVq).
#[test]
#[ignore = "pre-release: builds a ROM; the ram map's case of leaf DDhKVq stays warm"]
fn prerelease_a_bigsprite_over_an_edits_map_of_16_pixel_cells_builds_and_agrees() {
    agrees_on_both("cell16-edits", "cell 16 edits 16");
}

/// The help page's example: a `ram` map of 16-pixel cells, mended through
/// a map handle (leaf DDhKVq).
#[test]
fn a_bigsprite_over_a_ram_map_of_16_pixel_cells_builds_and_agrees() {
    agrees_on_both("cell16-ram", "cell 16 ram");
}

/// The `ldh` block of `std.bigsprite`'s help page: its one checked example.
fn help_example() -> String {
    let page = include_str!("../../../ldh-help/text/std/bigsprite.md");
    let (_, rest) = page.split_once("```ldh\n").expect("an example");
    let (code, _) = rest.split_once("```").expect("its end");
    code.to_owned()
}

/// The help page's example builds with `ldh build` (leaf DDhKVq): its
/// `ram` map of 16-pixel cells, mended through a map handle.
#[test]
fn the_help_pages_example_builds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("help-example", &help_example());
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/data/crypt.png"),
        dir.join("assets/tiles/crypt.png"),
    )
    .unwrap();
    fs::copy(
        dir.join("assets/bg/golem.png"),
        dir.join("assets/bg/ogre_idle.png"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("build/g.gb").is_file(), "the ROM");
}

/// Leaf tGcOM4: a scene-local `o` straight into the module's tasks
/// (`bigsprite.vanish(o, lair)`), and `stride` and `vanish` beside a second
/// `ram` map another scene shows, build and agree on both machines: the
/// tasks' `level` names the map their caller passes, not any map of the
/// tileset.
const TWO_RAM_MAPS: &str = r#"game Lair { target: dmg, edition: 1 }
use std.grid { Cell }
use std.bigsprite { Big }
tiles world_tiles (wall, water, floor, grass, inn, save_crystal, town_floor)
map lair cell 16 tiles world_tiles ram legend { '#': wall, '.': floor } """
##########
#........#
#........#
#........#
#........#
#........#
##########
"""
map world cell 16 tiles world_tiles ram legend { '#': wall, '.': grass } """
##########
#........#
##########
"""
picture ogre_idle 48x48 from "assets/bg/golem.png"
actor Ogre: Big 48x48 {
  cell: Cell = Cell(x: 4, y: 1)
  wide: u8 = 3
  tall: u8 = 3
  art: picture = ogre_idle
  shown: bool = false
}
scene Hall {
  map lair
  let o = spawn Ogre(pos: (64, 16)) else { goto Hall }
  bigsprite.show(o)
  await bigsprite.stride(o, lair, Cell(x: 3, y: 2))
  wait 3
  await bigsprite.vanish(o, lair)
  loop { yield }
}
scene Town {
  map world
  loop { yield }
}
start Hall
test T "the ogre is shown, strides and vanishes a row a tick" in Hall {
  tick 2
  expect Ogre.shown
  tick 4
  expect Ogre.cell.x == 3
  expect within 20: !Ogre.shown
}
"#;

/// Runs `source`'s test on both machines and asserts they agree.
fn passes_on_both(name: &str, source: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch(name, source);
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("interp: pass, rom: pass"), "{text}");
}

#[test]
fn a_scene_local_ogre_strides_and_vanishes_beside_a_second_ram_map_and_agrees() {
    passes_on_both("two-ram-maps", TWO_RAM_MAPS);
}

/// A task writes the actor it was handed, not the other single actor that
/// a scene local of the same slot number names.
const TWO_KINDS: &str = r#"game G { target: dmg, edition: 1 }
protocol Hurt { hp: u8 }
actor Orc: Hurt 8x8 { hp: u8 = 1 }
actor Imp: Hurt 8x8 { hp: u8 = 2 }
task hit(w: Hurt?) {
  if let b = w { b.hp = 5 }
  yield
}
scene S {
  let o = spawn Orc(pos: (4, 4)) else { goto S }
  let i = spawn Imp(pos: (8, 4)) else { goto S }
  await hit(i)
  loop { yield }
}
start S
test T "the imp is hurt and the orc is not" in S {
  tick 2
  expect Imp.hp == 5
  expect Orc.hp == 1
}
"#;

#[test]
fn a_task_hurts_the_actor_it_is_handed_not_a_scene_local_of_its_slot_number() {
    passes_on_both("two-kinds", TWO_KINDS);
}
