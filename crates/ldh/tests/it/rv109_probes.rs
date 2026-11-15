//! Review rv109's probes of 0f0155d8 (ldh-assets' 8x16 padding and
//! label-safe stems). They need gbcli (`LDH_GBCLI`, else a sibling
//! checkout's debug build); without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv109")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A 16x48 sheet, two 16x24 frames stacked, each frame's rows 0-7 shade 1,
/// 8-15 shade 2, 16-23 shade 3, written to `dir/<file>`.
fn two_frames(dir: &Path, file: &str) -> String {
    let mut shades = Vec::new();
    for y in 0..48u16 {
        let s = 1 + ((y % 24) / 8) as u8;
        shades.extend(std::iter::repeat_n(s, 16));
    }
    let path = dir.join(file);
    fs::write(&path, ldh_assets::png::encode(16, 48, &shades)).unwrap();
    path.display().to_string()
}

fn convert(path: &str, work: &Path) -> Result<ldh_interp::Art, ldh_assets::AssetError> {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
sprite two 16x24 from \"{path}\" (a, b)
scene S {{
  wait 1
}}
start S
"
    );
    ldh_assets::convert(&gbcli().unwrap(), &plan_of(&src, "."), work)
}

/// The control: the sheet under a plain file name pads and converts.
#[test]
fn rv109_a_plainly_named_16x24_sheet_pads() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("plain");
    let path = two_frames(&dir, "two.png");
    let art = convert(&path, &dir.join("work")).expect("converts");
    let two = &art.images["two"];
    // 2 tiles wide, 8 high (4 object rows): each 16x24 frame padded to 32.
    assert_eq!((two.asset.width, two.asset.height), (2, 8));
    let px = |c: u32, r: u32, tile: u32, x: u8, y: u8| {
        two.tile_at(c, r)
            .map_or(0, |e| two.pixel(e.index + tile, x, y))
    };
    for c in 0..2 {
        for (r, tile) in [(0, 0), (0, 1), (1, 0)] {
            for y in 0..8 {
                for x in 0..8 {
                    // Frame 1 (object rows 2 and 3) is frame 0 moved down.
                    assert_eq!(px(c, r, tile, x, y), px(c, r + 2, tile, x, y));
                    assert_ne!(px(c, r, tile, x, y), 0, "art at {c},{r},{tile}");
                }
            }
        }
        // Each frame's last 8 rows are the padding, clear.
        for r in [1, 3] {
            assert!((0..8).all(|y| (0..8).all(|x| px(c, r, 1, x, y) == 0)));
        }
    }
}

/// The same sheet with a frame size in its file name that is not the
/// declaration's (`two.16x16.png`; ldh reads the frame from the
/// declaration, 09). pad.rs asks gbcli's `pixels` op for the canonical
/// text by the file's own path, and gbcli lays rows out by the frame its
/// name gives (gbcli build/src/pixels.rs ▸ frame_size), so the text
/// holds 16-row blocks at y = 16, which cross the declared 24-row frame
/// row: pad_text refuses ("crosses a frame row") and the conversion
/// fails, though the art and the declaration are sound.
#[test]
#[ignore = "rv109 F2: a file name's frame size, not the declaration's, lays out the text pad.rs pads"]
fn rv109_a_sheet_whose_file_name_gives_another_frame_size_pads() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("named");
    let path = two_frames(&dir, "two.16x16.png");
    let art = convert(&path, &dir.join("work"));
    assert!(art.is_ok(), "{:?}", art.err());
}
