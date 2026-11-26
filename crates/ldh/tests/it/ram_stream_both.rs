//! Leaf MbIu2X: a `ram` map larger than the hardware map, the generated
//! floor an open-world game scrolls over, is streamed from its shadow on
//! both executors, and `ldh test --on both` has them agree on what a test
//! reads of the camera and of a cell the scene wrote (question 80 (4); 05 ▸
//! Camera and streaming). The build needs gbcli: without one the case says
//! so and passes.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

/// A 64 × 40 floor, `ram`, over the RPG's tiles: a ring on both axes. The
/// scene writes a cell far outside the ring at its start and one in it
/// while the camera runs, scrolls diagonally, and the test reads the
/// camera and both cells back.
fn game() -> String {
    let row: String = (0..64)
        .map(|c| if c % 7 == 0 { '#' } else { '.' })
        .collect();
    let rows = vec![row; 40].join("\n");
    format!(
        r#"game Floor {{ target: dmg, edition: 1 }}
tiles world_tiles (wall, water, floor, grass, inn, save_crystal, town_floor)
map floor cell 8 tiles world_tiles ram legend {{ '#': wall, '.': floor }} """
{rows}
"""
scene Walk {{
  map floor
  settile(floor, 50, 30, world_tiles.water)
  every frame {{
    camera.x += 3
    camera.y += 2
    if camera.x == 60 {{ settile(floor, 9, 2, world_tiles.grass) }}
  }}
  wait 9999
}}
start Walk
test T "the camera crosses the floor and the written cells read back" in Walk {{
  tick 80
  expect camera.x == 240
  expect camera.y == 160
  expect tile_at(floor, 50, 30) == world_tiles.water
  expect tile_at(floor, 9, 2) == world_tiles.grass
  expect tile_at(floor, 8, 2) == world_tiles.floor
}}
"#
    )
}

#[test]
fn a_streamed_ram_floor_agrees_on_both_executors() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ram-stream-both");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/rpg/assets/tiles/world_tiles.png"),
        dir.join("assets/tiles/world_tiles.png"),
    )
    .unwrap();
    fs::write(dir.join("g.ldh"), game()).unwrap();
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
