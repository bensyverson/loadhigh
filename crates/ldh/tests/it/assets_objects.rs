//! Edition 1's one object size, 8x16 (R14; rulings ▸ Eighty-ninth round
//! 3, question 565 (a)): ldh-assets pads each frame of a sheet whose frame
//! height is a multiple of 8 but not 16 with clear rows and sends gbcli
//! `objects: 8x16`, so gbcli cuts every sheet as the cartridge shows it:
//! a `W`x`H` frame is ⌈W/8⌉ × ⌈H/16⌉ objects (04 Revision 133), and the
//! interpreter's frame counts each object over 16 lines. The sheets are
//! `shot_game/assets/sprites/dot.png` (8x8) and `boss.png` (16x24), from
//! `shot_game/art.py`. They need gbcli (`LDH_GBCLI`, else a sibling
//! checkout's debug build); without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gbcli_protocol::ObjectSize;
use ldh_interp::ConvertedImage;

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;
use crate::unit_png::decode;

fn sprite(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/it/shot_game/assets/sprites")
        .join(name)
        .display()
        .to_string()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assets-objects")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The objects of frame 0 of `image`, a sheet of one frame: its units
/// with tiles.
fn objects(image: &ConvertedImage) -> usize {
    let rows = image.asset.height / image.object_tiles();
    (0..rows)
        .flat_map(|r| (0..image.asset.width).map(move |c| (c, r)))
        .filter(|&(c, r)| image.tile_at(c, r).is_some())
        .count()
}

#[test]
fn an_8x8_and_a_16x24_sprite_convert_as_8x16_objects() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
sprite dot 8x8 from \"{}\" (a)
sprite boss 16x24 from \"{}\" (a)
scene S {{
  wait 1
}}
start S
",
        sprite("dot.png"),
        sprite("boss.png")
    );
    let work = scratch("convert");
    let art = ldh_assets::convert(&gbcli, &plan_of(&src, "."), &work).expect("converts");
    let dot = &art.images["dot"];
    assert_eq!(dot.asset.object_size, Some(ObjectSize::Tall));
    // One object: 1 column, 2 tiles high (the frame padded to 16).
    assert_eq!((dot.asset.width, dot.asset.height), (1, 2));
    assert_eq!(objects(dot), 1);
    let e = dot.tile_at(0, 0).expect("the dot's object");
    // Its top tile is the art (index 1 in columns 0 to 6, 7 clear), its
    // bottom tile the padding, clear.
    assert!((0..8).all(|y| (0..7).all(|x| dot.pixel(e.index, x, y) == 1)));
    assert!((0..8).all(|y| dot.pixel(e.index, 7, y) == 0));
    assert!((0..8).all(|y| (0..8).all(|x| dot.pixel(e.index + 1, x, y) == 0)));
    let boss = &art.images["boss"];
    assert_eq!(boss.asset.object_size, Some(ObjectSize::Tall));
    // ⌈16/8⌉ × ⌈24/16⌉ = 4 objects, 4 tiles high.
    assert_eq!((boss.asset.width, boss.asset.height), (2, 4));
    assert_eq!(objects(boss), 4);
}

fn shoot(dir: &Path, gbcli: &Path, src: &str) -> Vec<u8> {
    fs::write(dir.join("g.ldh"), src).unwrap();
    let ts = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game/assets/tiles");
    fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    fs::copy(ts.join("ts.png"), dir.join("assets/tiles/ts.png")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["run", "g.ldh", "--logic-ticks", "2", "--shot", "out.png"])
        .current_dir(dir)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let (w, _, s) = decode(&fs::read(dir.join("out.png")).unwrap());
    assert_eq!(w, 160);
    s
}

/// Eleven 8x8 dots, ten on row 0 and the eleventh on row 1: as 8x16
/// objects the ten reach down over lines 8 to 15, so those lines hold
/// eleven objects and the last, the eleventh dot, is not drawn (the
/// line's ten), as on the cartridge. Cut in 8x8 objects it was.
#[test]
fn an_8x8_sprite_draws_as_an_8x16_object_and_counts_over_16_lines() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("dots");
    let s = shoot(
        &dir,
        &gbcli,
        &format!(
            "game G {{ target: dmg, edition: 1 }}
sprite dot 8x8 from \"{}\" (a)
tiles ts (empty, wall)
map field cell 8 ram legend {{ '.': empty, '@': empty spawn Dot in dots }} \"\"\"
@@@@@@@@@@.
..........@
\"\"\"
actor Dot 8x8 sprite dot {{
  wait 99
}}
pool dots: Dot[11]
scene S {{
  map field
  wait 99
}}
start S
",
            sprite("dot.png")
        ),
    );
    let at = |x: usize, y: usize| s[y * 160 + x];
    // Each of the ten on row 0: index 1 in columns 0 to 6, column 7 and
    // the padding below clear (the floor's white).
    for d in 0..10 {
        let x0 = d * 8;
        assert!(
            (0..8).all(|y| (x0..x0 + 7).all(|x| at(x, y) == 1)),
            "dot {d}"
        );
        assert!((0..8).all(|y| at(x0 + 7, y) == 0), "dot {d}'s clear column");
        assert!(
            (8..16).all(|y| (x0..x0 + 8).all(|x| at(x, y) == 0)),
            "dot {d}'s padding"
        );
    }
    assert!(
        (8..16).all(|y| (80..88).all(|x| at(x, y) == 0)),
        "the eleventh dot is the line's eleventh object"
    );
}

/// Ten 16x24 bosses, five a band, are 4 objects each, 40 in all: the
/// whole table. Cut in 8x8 objects each took 6, and the table stopped
/// at the seventh.
#[test]
fn ten_16x24_sprites_fill_the_table_at_four_objects_each() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("bosses");
    let s = shoot(
        &dir,
        &gbcli,
        &format!(
            "game G {{ target: dmg, edition: 1 }}
sprite boss 16x24 from \"{}\" (a)
tiles ts (empty, wall)
map field cell 8 ram legend {{ '.': empty, '@': empty spawn Boss in bosses }} \"\"\"
@..@..@..@..@
.............
.............
.............
.............
.............
.............
.............
@..@..@..@..@
\"\"\"
actor Boss 16x24 sprite boss {{
  wait 99
}}
pool bosses: Boss[10]
scene S {{
  map field
  wait 99
}}
start S
",
            sprite("boss.png")
        ),
    );
    let at = |x: usize, y: usize| s[y * 160 + x];
    for b in 0..10 {
        let (x0, y0) = ((b % 5) * 24, (b / 5) * 64);
        for (band, shade) in [(0, 1), (8, 2), (16, 3)] {
            assert!(
                (y0 + band..y0 + band + 8).all(|y| (x0..x0 + 15).all(|x| at(x, y) == shade)),
                "boss {b}, rows {band} to {}",
                band + 7
            );
        }
    }
}

/// The padding itself, on gbcli's canonical pixel text: frames of 8x8 in
/// a sheet of two frame rows, each moved down to its padded place and the
/// rows below it painted clear; with no `clear` entry in the legend, one
/// is added under a character the legend does not use.
#[test]
fn padding_moves_each_frame_row_down_and_paints_the_gap_clear() {
    let canonical = "format gbcli-pixels 1
size 8 16
color . #ffffff
color 0 #aaaaaa # light

rows 0 0
0000000.
0000000.
0000000.
0000000.
0000000.
0000000.
0000000.
0000000.

rows 0 8 # frame 1
.0000000
.0000000
.0000000
.0000000
.0000000
.0000000
.0000000
.0000000
";
    let pad = ldh_assets::Pad {
        width: 8,
        height: 8,
        padded: 16,
    };
    let clear = "!!!!!!!!\n".repeat(8);
    let expected = format!(
        "format gbcli-pixels 1
size 8 32
color . #ffffff
color 0 #aaaaaa # light
color ! clear

rows 0 0
{}
rows 0 16
{}
rows 0 8
{clear}
rows 0 24
{clear}",
        "0000000.\n".repeat(8),
        ".0000000\n".repeat(8)
    );
    assert_eq!(ldh_assets::pad::pad_text(canonical, pad), Ok(expected));
}

/// gbcli lays a sheet's rows out by the frame size in its file name, so
/// a block may cross the declared frame rows (rv109 F2): it is split at
/// them, each part moved to its own frame's padded place.
#[test]
fn padding_splits_a_block_that_crosses_frame_rows() {
    let pad = ldh_assets::Pad {
        width: 8,
        height: 8,
        padded: 16,
    };
    let across = "format gbcli-pixels 1\nsize 8 16\ncolor . clear\ncolor 0 #aaaaaa\n\nrows 0 4\n"
        .to_owned()
        + &"00000000\n".repeat(8);
    let out = ldh_assets::pad::pad_text(&across, pad).expect("pads");
    let rows = "00000000\n".repeat(4);
    assert!(out.contains(&format!("\nrows 0 4\n{rows}")), "{out}");
    assert!(out.contains(&format!("\nrows 0 16\n{rows}")), "{out}");
}

/// A canonical text's own `clear` entry is the padding's, and a layout
/// the padding cannot move (tiles) is refused, not guessed at.
#[test]
fn padding_reuses_the_clear_entry_and_refuses_what_it_cannot_move() {
    let pad = ldh_assets::Pad {
        width: 8,
        height: 8,
        padded: 16,
    };
    let text = "format gbcli-pixels 1\nsize 8 8\ncolor . clear\ncolor 0 #aaaaaa\n\nrows 0 0\n"
        .to_owned()
        + &"0000000.\n".repeat(8);
    let out = ldh_assets::pad::pad_text(&text, pad).expect("pads");
    assert!(!out.contains("color ! clear"), "{out}");
    assert!(
        out.ends_with(&format!("rows 0 8\n{}", "........\n".repeat(8))),
        "{out}"
    );
    let tiles = "format gbcli-pixels 1\nsize 8 8\ncolor 0 #aaaaaa\n\ntile a\n".to_owned()
        + &"00000000\n".repeat(8);
    assert!(ldh_assets::pad::pad_text(&tiles, pad).is_err());
}
