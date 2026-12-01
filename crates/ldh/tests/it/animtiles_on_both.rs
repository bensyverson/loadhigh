//! Background tile animation on the cartridge (04 §7 ▸ Background tile
//! animation; leaf nAfYnz): `ldh test --on both` holds the ROM's tile data
//! to the interpreter's at the end of every test (test_rom_look.rs), so a
//! game with a test `tick n` for each n in turn compares the ROM's
//! animated tiles after every tick: each step, and each tick that must not
//! step. A base the ROM stepped a tick early or late, or to another frame
//! or tile, diverges at its cell. Each case needs gbcli for the art:
//! without one it says so and passes. Warm: the first case, and the
//! held-frame finding's ticks; the rest are pre-release.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// The PNG of a strip of the drawings `looks` names, `side` pixels a
/// kind, each drawing different (a one-pixel frame, a diagonal, bars, a
/// checker, and from 4 on those with a dot), so a frame taken for another
/// shows.
fn strip(side: usize, looks: &[usize]) -> Vec<u8> {
    let kinds = looks.len();
    let mut shades = Vec::new();
    for y in 0..side {
        for &k in looks {
            for x in 0..side {
                let dot = k >= 4 && x == k % side && y == (k / 4) % side;
                shades.push(if dot {
                    3
                } else {
                    match k % 4 {
                        0 if x == 0 || y == 0 || x == side - 1 || y == side - 1 => 3,
                        0 => 1,
                        1 if x == y => 3,
                        1 if x + 1 == y || y + 1 == x => 2,
                        1 => 0,
                        2 if (y / 2) % 2 == 0 => 2,
                        2 => 0,
                        _ if (x + y) % 2 == 0 => 3,
                        _ => 1,
                    }
                });
            }
        }
    }
    ldh_assets::png::encode((side * kinds) as u16, side as u16, &shades)
}

/// A game folder of `source` (without its tests) and the strips, with a
/// test `tick n` for each n in `ticks`.
fn game(
    name: &str,
    source: &str,
    files: &[(&str, Vec<u8>)],
    ticks: RangeInclusive<u32>,
) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("animtiles-on-both")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    let mut text = format!("game G {{ target: dmg, edition: 1 }}\n{source}");
    for n in ticks {
        text.push_str(&format!(
            "test T{n} \"after {n} ticks\" {{\n  tick {n}\n}}\n"
        ));
    }
    std::fs::write(dir.join("g.ldh"), text).unwrap();
    dir
}

/// [`agree_at`] every tick from 1 to `ticks`.
#[track_caller]
fn agree(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: u32) {
    agree_at(name, source, files, 1..=ticks);
}

/// Runs the game's tests on both machines and asserts the one for each of
/// `ticks` agrees.
#[track_caller]
fn agree_at(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: RangeInclusive<u32>) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let n = ticks.clone().count();
    let dir = game(name, source, files, ticks);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        out.contains(&format!(
            "{n} tests on both: {n} pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error"
        )),
        "{name}:\n{out}"
    );
}

/// One declaration of four frames on a `cell 8` map, a base in several
/// cells: the first step is at tick 3, then every 3 ticks, over two full
/// cycles.
#[test]
fn a_cell_8_declaration_steps_on_the_interpreters_ticks() {
    let source = "tiles ts (grass, w1, w2, w3, w4)\n\
         animtiles water (w1, w2, w3, w4) every 3\n\
         map m cell 8 legend { '.': grass, 'w': w1 } \"\"\"\n\
         ..ww..ww\nw..ww..w\n.ww..ww.\nww..ww..\n\"\"\"\n\
         scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    agree(
        "cell8",
        source,
        &[("assets/tiles/ts.png", strip(8, &[0, 1, 2, 3, 4]))],
        26,
    );
}

/// Two `cell 16` declarations at the rates the rule staggers (every 4 and
/// every 6, offsets 0 and 1), one of them two bases in lockstep: a step
/// is four tiles, one entry.
#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_cell_16_declarations_stagger_as_the_interpreters_do() {
    let source = "tiles ts (grass, t1, t2, f1, f2, g1, g2)\n\
         animtiles torch (t1, t2) every 4\n\
         animtiles flags (f1, f2) (g1, g2) every 6\n\
         map m cell 16 legend { '.': grass, 't': t1, 'f': f1, 'g': g1 } \"\"\"\n\
         .t.f.g.t.\ng.t.f.g.t\n\"\"\"\n\
         scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    agree(
        "cell16",
        source,
        &[("assets/tiles/ts.png", strip(16, &[0, 1, 2, 3, 4, 5, 6]))],
        26,
    );
}

/// A frame held for two steps writes nothing on the held one.
#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_a_repeated_frame_holds_on_the_cartridge() {
    let source = "tiles ts (grass, f1, f2)\n\
         animtiles fire (f1, f1, f2) every 2\n\
         map m cell 8 legend { '.': grass, 'f': f1 } \"\"\"\n\
         .f.f.f.f\nf.f.f.f.\n\"\"\"\n\
         scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    agree(
        "held",
        source,
        &[("assets/tiles/ts.png", strip(8, &[0, 1, 2]))],
        14,
    );
}

/// A held frame queues nothing, seen through the write budget (review
/// rv271 F5): two `cell 16` bases (a step is 2 x 69 + 8 = 146, under B =
/// 170) that hold their first frame for a step, and a one-base declaration
/// every 7 ticks. On tick 35 (the shared schedule's first tick where they
/// meet) `hot`'s held step and `cold`'s step land together, 77 charged. A
/// ROM that queued the held step too would charge 215 and tear, where the
/// interpreter does not, so the tile data at the end of tick 35 differs.
/// Tile data alone cannot see a held step that queues the same pixels
/// again, which is why this meets a second step on one tick. Warm, the
/// tests end around that tick; the whole run is
/// [`prerelease_a_held_frame_agrees_after_every_tick`].
#[test]
fn a_held_frame_queues_nothing_beside_a_step_that_fills_the_budget() {
    held_frame(34..=36);
}

#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_a_held_frame_agrees_after_every_tick() {
    held_frame(1..=40);
}

fn held_frame(ticks: RangeInclusive<u32>) {
    let source = "tiles ts (grass, a0, a1, b0, b1, r0, r1)\n\
         animtiles hot (a0, a0, a1) (b0, b0, b1) every 5\n\
         animtiles cold (r0, r1) every 7\n\
         map m cell 16 legend { '.': grass, 'a': a0, 'b': b0, 'r': r0 } \"\"\"\n\
         .a.b.r.\n\"\"\"\n\
         scene S {\n  map m\n  loop { yield }\n}\nstart S\n";
    agree_at(
        &format!("held-budget-{}", ticks.start()),
        source,
        &[("assets/tiles/ts.png", strip(16, &[0, 1, 2, 3, 4, 5, 6]))],
        ticks,
    );
}

/// A `goto` to another scene of the same tileset restarts the count: the
/// old scene's tick that started it steps, the new scene's first tick
/// writes frame 0 again.
#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_a_goto_restarts_the_animation_in_the_new_scene() {
    let source = "tiles ts (grass, w1, w2, w3)\n\
         animtiles water (w1, w2, w3) every 2\n\
         map m cell 8 legend { '.': grass, 'w': w1 } \"\"\"\n\
         ww..ww..\n..ww..ww\n\"\"\"\n\
         scene A {\n  map m\n  wait 5\n  goto B\n}\n\
         scene B {\n  map m\n  loop { yield }\n}\n\
         start A\n";
    agree(
        "goto",
        source,
        &[("assets/tiles/ts.png", strip(8, &[0, 1, 2, 3]))],
        18,
    );
}

/// A scene whose map has another tileset runs none of the declarations,
/// and one that comes back to the animated tileset starts it over.
#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_a_scene_of_another_tileset_runs_none_and_a_return_starts_over() {
    let source = "tiles ts (grass, w1, w2)\ntiles other (rock, ore)\n\
         animtiles water (w1, w2) every 2\n\
         map m cell 8 legend { '.': grass, 'w': w1 } \"\"\"\n\
         ww..ww..\n..ww..ww\n\"\"\"\n\
         map o cell 8 legend { 'r': rock, 'o': ore } \"\"\"\n\
         roro\n\"\"\"\n\
         scene A {\n  map m\n  wait 3\n  goto B\n}\n\
         scene B {\n  map o\n  wait 3\n  goto C\n}\n\
         scene C {\n  map m\n  loop { yield }\n}\n\
         start A\n";
    let files = [
        ("assets/tiles/ts.png", strip(8, &[0, 1, 2])),
        ("assets/tiles/other.png", strip(8, &[3, 0])),
    ];
    agree("away", source, &files, 18);
}

/// A banked game: three scenes, each with a long script it never reaches
/// the end of, force the banked layout, so each scene runs with its own
/// bank mapped and the tileset's frames are in one of them, which a step
/// maps around its copy into the queue (animtiles.asm, `ANIM_BANKED`).
/// Each scene waits two ticks and goes to the next, so every scene's
/// steps are compared.
#[test]
#[ignore = "pre-release: builds a ROM and boots it once per tick"]
fn prerelease_a_banked_games_frames_are_read_from_their_bank() {
    let steps: String = (0..300)
        .map(|i| format!("    x += {}\n    wait 1\n", i % 7 + 1))
        .collect();
    let scene = |name: &str, next: &str| {
        format!(
            "scene {name} {{\n  map m\n  wait 2\n  if x == 99 {{\n{steps}  }}\n  goto {next}\n}}\n"
        )
    };
    let source = format!(
        "var x: u8 = 0\ntiles ts (grass, w1, w2, w3)\n\
         animtiles water (w1, w2, w3) every 2\n\
         map m cell 8 legend {{ '.': grass, 'w': w1 }} \"\"\"\n..ww..ww\nww..ww..\n\"\"\"\n{}{}{}start S0\n",
        scene("S0", "S1"),
        scene("S1", "S2"),
        scene("S2", "S0"),
    );
    agree(
        "banked",
        &source,
        &[("assets/tiles/ts.png", strip(8, &[0, 1, 2, 3]))],
        24,
    );
    let Some(bin) = gbcli() else {
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("animtiles-on-both")
        .join("banked");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let sym = std::fs::read_to_string(dir.join("g.sym")).unwrap();
    let bank = sym
        .lines()
        .find(|l| l.ends_with(" TilesetTiles0"))
        .and_then(|l| l.split(':').next())
        .unwrap_or_else(|| panic!("TilesetTiles0 in {sym}"));
    assert_ne!(bank, "00", "the frames are in a switchable bank");
}
