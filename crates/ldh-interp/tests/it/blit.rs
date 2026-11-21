//! `blit(picture, col, row)` (04 §7; question 520 (a), rulings ▸
//! Eighty-eighth round 7): the picture drawn as background tiles from cell
//! (col, row) of the first hardware map, one write entry per tile row of
//! the picture's width, read from the typed AST's picture size. On `dmg`
//! (B 170, E 5, H 8) a 160x144 picture is 18 entries of 20 + 5.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, TileEntry};
use ldh_interp::{Art, ConvertedImage, DebugCheck, Interp, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, input, not_run, parse_clean, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }
picture full 160x144 from \"full.png\"
picture small 16x16 from \"small.png\"
var c31: u8 = 31
var c0: u8 = 0
var c30: u8 = 30
";

fn shaped(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let src = format!("{GAME}scene Room {{\n{body}  wait 9\n}}\nstart Room\n");
    let files = parse_clean("t.ldh", &src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape)
}

/// `(backlog.visible, tear)` after each tick.
fn queue(body: &str, ticks: u32) -> Vec<(u32, u32)> {
    shaped(body, ticks)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

#[test]
fn a_blit_queues_one_entry_per_tile_row_of_its_width() {
    // 18 entries of 25: the first drain spends H and six entries (158),
    // the next two six each, the group torn between.
    assert_eq!(
        queue("  wait 1\n  allow tear { blit(full, 0, 0) }\n", 4),
        [(0, 0), (300, 1), (150, 2), (0, 2)]
    );
}

#[test]
fn a_small_blit_fits_one_drain() {
    // Two entries of 2 + 5 behind the header: 22.
    assert_eq!(
        queue("  wait 1\n  blit(small, 3, 4)\n", 3),
        [(0, 0), (0, 0), (0, 0)]
    );
}

#[test]
fn a_full_screen_blit_outside_a_cut_tears() {
    // The constant case is D-WRITES-EXCEED-BUDGET; a column only the run
    // knows is not.
    match shaped("  wait 1\n  blit(full, c0, 0)\n", 3) {
        Err(RunError::Debug {
            tick: 1,
            check: DebugCheck::UnallowedTear,
        }) => {}
        other => panic!("expected the tear at tick 1, got {other:?}"),
    }
}

#[test]
fn a_blit_in_the_first_tick_lands_unbudgeted() {
    assert_eq!(queue("  blit(full, 0, 0)\n", 2), [(0, 0), (0, 0)]);
}

fn outside(col: i64, row: i64, width: u16, height: u16) -> Result<(), RunError> {
    Err(RunError::Debug {
        tick: 0,
        check: DebugCheck::BlitOutsideMap {
            col,
            row,
            width,
            height,
        },
    })
}

fn stop(body: &str) -> Result<(), RunError> {
    shaped(body, 2).map(|_| ())
}

/// Question 573 (a): a debug check, as a text outside the map is (465);
/// the checker refuses the constant case, D-BLIT-OUTSIDE-MAP. Before, the
/// run stopped as Unsupported, the ROM's writes there undecided.
#[test]
fn a_blit_past_the_maps_right_or_bottom_edge_is_a_debug_check() {
    assert_eq!(stop("  blit(small, c31, 0)\n"), outside(31, 0, 2, 2));
    assert_eq!(stop("  blit(small, 0, c31)\n"), outside(0, 31, 2, 2));
    assert_eq!(stop("  blit(full, c31, c0)\n"), outside(31, 0, 20, 18));
}

#[test]
fn a_blit_that_ends_on_the_maps_last_cell_runs() {
    assert_eq!(stop("  blit(small, c30, c30)\n"), Ok(()));
}

#[test]
fn a_constant_blit_past_the_edge_is_not_run() {
    for body in ["  blit(full, 13, 0)\n", "  blit(small, 0, 31)\n"] {
        let src = format!("{GAME}scene Room {{\n{body}  wait 9\n}}\nstart Room\n");
        not_run(&parse_clean("t.ldh", &src), "D-BLIT-OUTSIDE-MAP");
    }
}

#[test]
fn the_blit_check_is_worded_with_the_picture_and_its_cell() {
    let e = stop("  blit(small, c31, 0)\n").unwrap_err();
    assert_eq!(
        e.to_string(),
        "a debug check fired in tick 0: a blit of a 2x2-tile picture from cell (31, 0) runs past the hardware's tile map"
    );
    assert_eq!(
        e.debug_check().map(DebugCheck::name),
        Some("blit_outside_map")
    );
}

#[test]
fn a_blit_on_a_double_map_stops() {
    let src = format!(
        "{GAME}tiles ts (empty, wall)\nmap m cell 8 ram double legend {{ '.': empty }} \"\"\"\n..\n\"\"\"\nscene Room {{\n  map m\n  blit(small, 0, 0)\n  wait 9\n}}\nstart Room\n"
    );
    let files = parse_clean("t.ldh", &src);
    match run_shaped(&files, &input(2, &[]), TraceShape::default()) {
        Err(RunError::Unsupported(u)) => {
            assert_eq!(u.what, "a blit on a `double` map (the `double` lane)")
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

/// One 8x8 tile of 2bpp whose every pixel is color index `c`.
fn solid(c: u8) -> Vec<u8> {
    let lo = if c & 1 != 0 { 0xFF } else { 0 };
    let hi = if c & 2 != 0 { 0xFF } else { 0 };
    [lo, hi].repeat(8)
}

#[test]
fn the_frame_draws_a_blitted_pictures_tiles_from_its_art() {
    let src = format!("{GAME}scene Room {{\n  blit(small, 1, 2)\n  wait 9\n}}\nstart Room\n");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    // A 2x2 picture whose tiles are 1, 2, 3 and 1 again, left to right
    // then down.
    let entry = |index| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    let small = ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Bg,
            source: "small.png".into(),
            label: "small".into(),
            width: 2,
            height: 2,
            tiles: 3,
            frames: None,
            objects: None,
            object_size: None,
            obp: None,
            preview: String::new(),
            tile_map: vec![entry(0), entry(1), entry(2), entry(0)],
            gbc: None,
        },
        data: [solid(1), solid(2), solid(3)].concat(),
    };
    let art = Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([("small".to_owned(), small)]),
        fonts: BTreeMap::new(),
    };
    let f = interp.frame(&art);
    let at = |x: u16, y: u16| f.shade(x, y);
    // Cell (1, 2) is pixel (8, 16).
    assert_eq!([at(8, 16), at(16, 16), at(8, 24), at(16, 24)], [1, 2, 3, 1]);
    assert_eq!(at(0, 16), 0, "left of the picture");
    assert_eq!(at(24, 16), 0, "right of the picture");
}
