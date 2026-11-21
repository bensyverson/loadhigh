//! What the camera streamer's tests share: two-shade tile art, a map
//! literal from a grid of walls, and a run that checks every frame's
//! background against the map at the camera on both axes.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, RunError};

use crate::support::{check, parse_clean};

/// The game header and the two-kind tileset every map here uses.
pub const HEAD: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

/// A map as walls, row by row.
pub type Grid = Vec<Vec<bool>>;

/// `cols` × `rows` cells, no two columns and no two rows alike: cell (c,
/// r) is a wall when bit r mod 6 of c differs from bit c mod 6 of r.
pub fn pattern(cols: usize, rows: usize) -> Grid {
    (0..rows)
        .map(|r| {
            (0..cols)
                .map(|c| ((c >> (r % 6)) & 1) != ((r >> (c % 6)) & 1))
                .collect()
        })
        .collect()
}

pub fn literal(grid: &[Vec<bool>]) -> String {
    grid.iter()
        .map(|row| {
            row.iter()
                .map(|&w| if w { '#' } else { '.' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `map NAME cell 8 STORAGE` of `grid`, `.` empty and `#` wall.
pub fn map_decl(name: &str, storage: &str, grid: &[Vec<bool>]) -> String {
    format!(
        "map {name} cell 8 {storage} legend {{ '.': empty, '#': wall }} \"\"\"\n{}\n\"\"\"\n",
        literal(grid)
    )
}

fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

/// `ts`: `empty` shade 0, `wall` shade 3.
pub fn art() -> Art {
    let entry = |index| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    let asset = ImageAsset {
        kind: ImageKind::Tiles,
        source: "assets/tiles/ts.png".to_owned(),
        label: "ts".to_owned(),
        width: 2,
        height: 1,
        tiles: 2,
        frames: None,
        objects: None,
        object_size: None,
        obp: None,
        preview: String::new(),
        tile_map: vec![entry(0), entry(1)],
        gbc: None,
    };
    let ts = ConvertedImage {
        asset,
        data: [solid(0), solid(3)].concat(),
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("ts".to_owned(), ts)]),
        fonts: BTreeMap::new(),
    }
}

/// Runs `src` for `ticks` ticks and checks each frame against the grid
/// `want(tick)` gives (None: skip the tick) at the camera, on both axes,
/// over `shown_rows` rows of the screen from its top. Gives each tick's
/// camera, whole pixels.
pub fn frames_match(
    src: &str,
    ticks: u32,
    shown_rows: u16,
    want: &dyn Fn(u32) -> Option<Grid>,
) -> Vec<(i64, i64)> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let art = art();
    let mut cams = Vec::new();
    for t in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("tick {t}: {e}"));
        let c = interp.record().camera;
        let (cx, cy) = (c.x >> 8, c.y >> 8);
        cams.push((cx, cy));
        let Some(grid) = want(t) else { continue };
        let f = interp.frame(&art);
        // Every 4th pixel each way, which meets each cell shown.
        for y in (0..shown_rows * 8).step_by(4) {
            for x in (0..160u16).step_by(4) {
                let mx = (cx + i64::from(x)) as usize / 8;
                let my = (cy + i64::from(y)) as usize / 8;
                let want = if grid[my][mx] { 3 } else { 0 };
                assert_eq!(
                    f.shade(x, y),
                    want,
                    "tick {t}, camera ({cx}, {cy}): pixel ({x}, {y}), map cell ({mx}, {my})"
                );
            }
        }
    }
    cams
}

/// The error that stops `src` within `ticks` ticks, if one does.
pub fn error_of(src: &str, ticks: u32) -> Option<RunError> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    (0..ticks).find_map(|_| interp.tick(&[]).err())
}
