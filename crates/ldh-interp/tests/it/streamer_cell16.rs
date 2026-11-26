//! The camera streamer's `cell 16` lines (Revision 1368): a map's own grid
//! is in cells, each two by two tiles, so the hardware map's 32-tile ring
//! holds 16 cells a side. A due line is a map cell column or row; a cell
//! of it is two entries on two hardware rows, written from the map's tiles
//! as they stand.

use ldh_interp::RunError;
use ldh_target::Target;
use ldh_target::stream::{Axis, CellTiles};

use crate::stream_view::{HEAD, literal, pattern};
/// Two `cell 16` kinds, `empty` shade 0 and `wall` shade 3: each four tiles,
/// in a strip two kinds a row.
fn art16() -> ldh_interp::Art {
    use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
    use std::collections::BTreeMap;
    let solid = |c: u8| {
        let lo = if c & 1 != 0 { 0xFF } else { 0 };
        let hi = if c & 2 != 0 { 0xFF } else { 0 };
        [lo, hi].repeat(8)
    };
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
        width: 4,
        height: 2,
        tiles: 8,
        frames: None,
        objects: None,
        object_size: None,
        obp: None,
        preview: String::new(),
        tile_map: (0..8).map(entry).collect(),
        gbc: None,
    };
    let mut data = Vec::new();
    for t in 0..8 {
        // A 4-wide strip packs two ``cell 16`` kinds a row: kind 0's four
        // tiles are the first two columns, kind 1's the last two.
        data.extend(solid(if t % 4 < 2 { 0 } else { 3 }));
    }
    let ts = ldh_interp::ConvertedImage { asset, data };
    ldh_interp::Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("ts".to_owned(), ts)]),
        fonts: BTreeMap::new(),
    }
}

/// `map NAME cell 16 STORAGE` of `grid`, `.` empty and `#` wall.
fn map16(name: &str, storage: &str, grid: &[Vec<bool>]) -> String {
    format!(
        "map {name} cell 16 {storage} legend {{ '.': empty, '#': wall }} \"\"\"\n{}\n\"\"\"\n",
        literal(grid)
    )
}

/// A scene showing `m`, jumping the camera to `(x, y)` in its first tick
/// and then scrolling it `dx` a tick for `half` ticks and back.
fn mover(map: &str, x: i64, y: i64, dx: i64, half: u32) -> String {
    format!(
        "{HEAD}{map}var t: u16 = 0
scene Level {{
  map m
  camera = ({x}, {y})
  every frame {{
    t += 1
    if t <= {half} {{ camera.x += {dx} }} else {{ camera.x -= {dx} }}
  }}
  wait 9999
}}
start Level
"
    )
}

/// Runs `src` for `ticks` ticks and checks each frame's pixels against the
/// `cell 16` grid at the camera, every 4th pixel each way (each map cell is
/// 16 px).
fn frames_match16(src: &str, ticks: u32, grid: &[Vec<bool>]) -> Vec<(i64, i64)> {
    let files = crate::support::parse_clean("t.ldh", src);
    let checked = crate::support::check(&files);
    let mut interp = ldh_interp::Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let art = art16();
    let mut cams = Vec::new();
    for t in 0..ticks {
        interp
            .tick(&[])
            .unwrap_or_else(|e| panic!("tick {t}: {e:?}"));
        let c = interp.record().camera;
        let (cx, cy) = (c.x >> 8, c.y >> 8);
        cams.push((cx, cy));
        let f = interp.frame(&art);
        for y in (0..136u16).step_by(8) {
            for x in (0..160u16).step_by(8) {
                let mx = (cx + i64::from(x)) as usize / 16;
                let my = (cy + i64::from(y)) as usize / 16;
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

#[test]
fn a_gained_cell_column_draws_its_two_tile_columns_on_both_rows() {
    let g = pattern(40, 20);
    // The camera jumps in its first tick (display off, drawn whole), then
    // scrolls right 4 px a tick, a cell every four ticks.
    let src = mover(&map16("m", "", &g), 200, 0, 4, 40);
    let cams = frames_match16(&src, 80, &g);
    assert!(cams.contains(&(200, 0)));
    let p = Target::Dmg.profile();
    assert_eq!(p.ring_cells(Axis::X, CellTiles::TWO), 16);
}

/// A `cell 16` `ram` map past the hardware map is drawn from its shadow
/// as a ROM one is (question 80 (4); leaf MbIu2X), a cell the program
/// wrote in the scene's start included, in the ring and past it.
#[test]
fn a_cell_16_ram_map_streams_from_its_shadow() {
    let g = pattern(40, 20);
    let mut want = g.clone();
    want[3][30] = !want[3][30];
    want[2][4] = !want[2][4];
    let kind = |wall: bool| if wall { "ts.wall" } else { "ts.empty" };
    let src = format!(
        "{HEAD}{}var t: u16 = 0
scene Level {{
  map m
  settile(m, 30, 3, {})
  settile(m, 4, 2, {})
  every frame {{
    t += 1
    if t <= 40 {{ camera.x += 8 }} else {{ camera.x -= 8 }}
  }}
  wait 9999
}}
start Level
",
        map16("m", "ram", &g),
        kind(want[3][30]),
        kind(want[2][4]),
    );
    let cams = frames_match16(&src, 82, &want);
    assert!(cams.contains(&(320, 0)));
}

#[test]
fn a_cell_16_map_scrolls_down_a_row_a_cell_at_a_time() {
    let g = pattern(20, 40);
    let src = format!(
        "{HEAD}{}var t: u16 = 0
scene Level {{
  map m
  camera = (0, 100)
  every frame {{
    t += 1
    if t <= 40 {{ camera.y += 4 }} else {{ camera.y -= 4 }}
  }}
  wait 9999
}}
start Level
",
        map16("m", "", &g)
    );
    let cams = frames_match16(&src, 80, &g);
    assert!(cams.contains(&(0, 100)));
}

/// A camera move of seven cells in a tick (112 px) outruns the ring's lead
/// and shows an undrawn column: the camera-speed check, naming the cell.
#[test]
fn a_cell_16_jump_past_the_lead_shows_an_undrawn_cell() {
    let g = pattern(40, 20);
    let src = format!(
        "{HEAD}{}scene Level {{
  map m
  wait 2
  camera.x = 120
  wait 99
}}
start Level
",
        map16("m", "", &g)
    );
    match crate::stream_view::error_of(&src, 4) {
        Some(RunError::Debug {
            check: ldh_interp::DebugCheck::CameraTooFast { axis, .. },
            ..
        }) => assert_eq!(axis, Axis::X),
        e => panic!("expected the camera-speed check, got {e:?}"),
    }
}

/// The interpreter's refusal of `src`, at its construction.
fn refusal(src: &str) -> String {
    let files = crate::support::parse_clean("p.ldh", src);
    let checked = crate::support::check(&files);
    match ldh_interp::Interp::new(&checked) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("the interpreter starts it"),
    }
}

/// A `cell 16` `edits` map past the hardware map keeps a named refusal,
/// at its declaration, the lowering's (05 ▸ Camera and streaming): the
/// camera streamer's ring does not draw a logged `cell 16` cell.
#[test]
fn a_cell_16_edits_map_past_the_hardware_map_is_refused() {
    let src = format!(
        "{HEAD}{}scene Level {{\n  map m\n  settile(m, 30, 2, ts.wall)\n  loop {{ yield }}\n}}\nstart Level\n",
        map16("m", "edits 4", &pattern(40, 20))
    );
    let text = refusal(&src);
    assert!(
        text.contains("a `cell 16` `edits` map past the hardware map"),
        "{text}"
    );
}

/// A `cell 16` `edits` map within the hardware map runs, whether or not a
/// scene shows it, and a `settile` of its log draws the cell as its two
/// by two tiles (Revision 1369's reading, back; leaf DDhKVq): the cell's
/// 16 pixels turn wall, its neighbors do not.
#[test]
fn a_cell_16_edits_map_within_the_hardware_map_draws_its_settile() {
    let grid = vec![vec![false; 4]; 2];
    let src = format!(
        "{HEAD}{}scene Level {{\n  map m\n  settile(m, 1, 0, ts.wall)\n  loop {{ yield }}\n}}\nstart Level\n",
        map16("m", "edits 4", &grid)
    );
    let files = crate::support::parse_clean("p.ldh", &src);
    let checked = crate::support::check(&files);
    let mut interp = ldh_interp::Interp::new(&checked).expect("starts");
    let art = art16();
    for _ in 0..4 {
        interp.tick(&[]).expect("ticks");
    }
    let f = interp.frame(&art);
    for (x, y, want) in [
        (16, 0, 3),
        (24, 8, 3),
        (31, 15, 3),
        (8, 0, 0),
        (32, 0, 0),
        (16, 16, 0),
    ] {
        assert_eq!(f.shade(x, y), want, "pixel ({x}, {y})");
    }
    let unshown = format!(
        "{HEAD}{}scene Level {{\n  loop {{ yield }}\n}}\nstart Level\n",
        map16("m", "edits 4", &grid)
    );
    let files = crate::support::parse_clean("p.ldh", &unshown);
    let checked = crate::support::check(&files);
    ldh_interp::Interp::new(&checked).expect("a map no scene shows starts too");
}

/// The near misses still run: a `cell 8` `edits` map, and a `cell 16` map
/// with no log, each with a `settile` that draws.
#[test]
fn a_cell_8_edits_map_and_a_cell_16_map_without_a_log_still_run() {
    let grid = pattern(4, 2);
    for (decl, label) in [
        (
            crate::stream_view::map_decl("m", "edits 4", &grid),
            "cell 8 edits",
        ),
        (map16("m", "ram", &grid), "cell 16 ram"),
    ] {
        let src = format!(
            "{HEAD}{decl}scene Level {{\n  map m\n  settile(m, 0, 0, ts.wall)\n  loop {{ yield }}\n}}\nstart Level\n"
        );
        let files = crate::support::parse_clean("p.ldh", &src);
        let checked = crate::support::check(&files);
        let mut interp =
            ldh_interp::Interp::new(&checked).unwrap_or_else(|e| panic!("{label}: {e}"));
        for _ in 0..4 {
            interp.tick(&[]).unwrap_or_else(|e| panic!("{label}: {e}"));
        }
    }
}
