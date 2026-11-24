//! Leaf av7bXi, item 3: `std.bigsprite`'s tasks pass the actor's own `self`
//! (`bigsprite.stride(self, level, cell)`), which the backend refused as "a
//! use of `self`". The same program, with the picture and tiles the RPG
//! example draws, now builds, and the ROM and the interpreter agree on its
//! test. The map is an `edits` map of 8-pixel cells: `repaint` through a
//! map handle needs an `edits` log and no `ram` map, and an `edits` map of
//! 16-pixel cells is not built yet (the help page's example, a `ram` map
//! of 16-pixel cells, still stops there). The build needs gbcli: without
//! one the case says so and passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const GAME: &str = r#"game Lair { target: dmg, edition: 1 }
use std.grid { Cell }
use std.bigsprite { Big }
tiles world_tiles (wall, water, floor, grass, inn, save_crystal, town_floor)
map lair cell 8 tiles world_tiles edits 16 legend { '#': wall, '.': floor } """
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

fn scratch() -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("bigsprite-build")
        .join("lair");
    let _ = fs::remove_dir_all(&dir);
    for sub in ["bg", "tiles"] {
        fs::create_dir_all(dir.join("assets").join(sub)).unwrap();
    }
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rpg/assets");
    for file in ["bg/golem.png", "tiles/world_tiles.png"] {
        fs::copy(art.join(file), dir.join("assets").join(file)).unwrap();
    }
    fs::write(dir.join("g.ldh"), GAME).unwrap();
    dir
}

#[test]
fn a_bigsprite_that_strides_builds_and_agrees_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch();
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
