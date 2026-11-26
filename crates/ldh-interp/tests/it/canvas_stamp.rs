//! `stamp(c, s, frame, x, y)` on the interpreter (04 §7 ▸ Canvases,
//! Revision 1860; leaf bclJUH): a frame's pixels drawn from the sheet the
//! host placed, a pixel's color index its ink and index 0 clear, clipped
//! at the canvas and at the sprite's declared frame; a frame past the
//! sprite's is a stop, and a sprite whose sheet the run was not given
//! still stops by name.

use std::collections::BTreeMap;

use gbcli_protocol::{Flip, ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{ConvertedImage, Interp, Placement, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

/// A one-object-wide, one-object-tall sheet (8x16 objects) of `frames`
/// frames: frame `f`'s object is tiles `2f` and `2f + 1` of `tiles`, with
/// `flips[f]`. `tiles` is the sheet's whole 2bpp data.
fn sheet(name: &str, tiles: Vec<u8>, flips: &[Flip]) -> ConvertedImage {
    let frames = flips.len() as u32;
    ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: format!("assets/sprites/{name}.png"),
            label: name.to_owned(),
            width: frames,
            height: 1,
            tiles: frames * 2,
            frames: Some(frames),
            objects: Some(frames),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: (0..frames)
                .map(|f| {
                    Some(TileEntry {
                        index: f * 2,
                        flip: flips[f as usize],
                        palette: None,
                    })
                })
                .collect(),
            gbc: None,
        },
        data: tiles,
    }
}

/// Frame 0: row 0 is shade 1 in columns 0 to 3 and shade 3 in 4 to 7, row
/// 1 shade 2 in columns 0 to 3 and clear after; every other row of the top
/// tile clear; the bottom tile (rows 8 to 15) all shade 3, which an 8x8
/// sprite's declared frame must not draw.
fn brush_tiles() -> Vec<u8> {
    let mut t = vec![0u8; 32];
    t[0] = 0xFF; // row 0 low plane
    t[1] = 0x0F; // row 0 high plane
    t[2] = 0x00; // row 1 low plane
    t[3] = 0xF0; // row 1 high plane
    for r in 0..8 {
        t[16 + r * 2] = 0xFF;
        t[17 + r * 2] = 0xFF;
    }
    t
}

fn placement(name: &str, image: ConvertedImage) -> Placement {
    Placement {
        sheets: BTreeMap::from([(name.to_owned(), image)]),
        ..Placement::default()
    }
}

/// `src` run for `ticks` with `placement`; the records or the stop.
fn run_with(src: &str, ticks: u32, placement: Placement) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap();
    interp.set_shape(TraceShape::default());
    interp.set_placement(placement);
    let mut out = Vec::new();
    for _ in 0..ticks {
        interp.tick(&[])?;
        out.push(interp.record());
    }
    Ok(out)
}

const HEAD: &str = "game G { target: dmg, edition: 1 }\ncanvas pad 16x16\nsprite brush 8x8 (a, b)\nvar p00: u8 = 9\nvar p30: u8 = 9\nvar p40: u8 = 9\nvar p01: u8 = 9\nvar p41: u8 = 9\nvar p02: u8 = 9\nvar p08: u8 = 9\n";

fn program(body: &str) -> String {
    format!("{HEAD}scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

const READS: &str = "  p00 = ink_at(pad, 0, 0)\n  p30 = ink_at(pad, 3, 0)\n  p40 = ink_at(pad, 4, 0)\n  p01 = ink_at(pad, 0, 1)\n  p41 = ink_at(pad, 4, 1)\n  p02 = ink_at(pad, 0, 2)\n  p08 = ink_at(pad, 0, 8)\n";

fn two_frames() -> ConvertedImage {
    let mut t = brush_tiles();
    // Frame 1 is frame 0's tiles again, flipped by the sheet's tile map.
    t.extend(brush_tiles());
    sheet("brush", t, &[Flip::default(), Flip::X])
}

fn var(r: &TraceRecord, n: &str) -> i64 {
    r.vars[n]
}

#[test]
fn a_frames_color_index_is_its_ink_and_color_0_leaves_the_canvas() {
    let src = program(&format!(
        "  fill(pad, 1)\n  stamp(pad, brush, 0, 0, 0)\n{READS}"
    ));
    let r = run_with(&src, 1, placement("brush", two_frames())).unwrap();
    let r = &r[0];
    assert_eq!(var(r, "p00"), 1, "row 0, columns 0 to 3: shade 1");
    assert_eq!(var(r, "p30"), 1);
    assert_eq!(var(r, "p40"), 3, "row 0, columns 4 to 7: shade 3");
    assert_eq!(var(r, "p01"), 2, "row 1, columns 0 to 3: shade 2");
    assert_eq!(var(r, "p41"), 1, "color 0 left the filled ink 1 alone");
    assert_eq!(var(r, "p02"), 1, "so did a clear row");
}

#[test]
fn the_part_of_the_padded_object_below_the_declared_frame_is_not_drawn() {
    let src = program(&format!("  stamp(pad, brush, 0, 0, 0)\n{READS}"));
    let r = run_with(&src, 1, placement("brush", two_frames())).unwrap();
    assert_eq!(var(&r[0], "p08"), 0, "row 8 is padding: the sprite is 8x8");
}

#[test]
fn a_tile_maps_flip_mirrors_the_frame() {
    let src = program(&format!("  stamp(pad, brush, 1, 0, 0)\n{READS}"));
    let r = run_with(&src, 1, placement("brush", two_frames())).unwrap();
    let r = &r[0];
    // Frame 1 is frame 0 flipped in x: shade 3 now in columns 0 to 3.
    assert_eq!(var(r, "p00"), 3);
    assert_eq!(var(r, "p40"), 1);
    assert_eq!(var(r, "p01"), 0, "row 1's clear columns are on the left");
    assert_eq!(var(r, "p41"), 2);
}

#[test]
fn a_stamp_off_the_canvas_draws_the_part_inside_and_never_fails() {
    // At x 12 the frame's columns 4 to 7 fall past a 16-wide canvas; at
    // y 252 and x 255, everything does.
    let src = program(
        "  stamp(pad, brush, 0, 12, 0)\n  stamp(pad, brush, 0, 255, 255)\n  stamp(pad, brush, 0, 0, 252)\n  p00 = ink_at(pad, 12, 0)\n  p30 = ink_at(pad, 15, 0)\n  p40 = ink_at(pad, 0, 15)",
    );
    let r = run_with(&src, 1, placement("brush", two_frames())).unwrap();
    assert_eq!(var(&r[0], "p00"), 1);
    assert_eq!(var(&r[0], "p30"), 1, "column 3 is still shade 1");
    assert_eq!(var(&r[0], "p40"), 0);
}

#[test]
fn stamping_the_same_pixels_twice_marks_nothing_new_dirty() {
    let src = program(
        "  stamp(pad, brush, 0, 0, 0)\n  first = pad.pending\n  wait 40\n  stamp(pad, brush, 0, 0, 0)\n  again = pad.pending",
    )
    .replace("var p00", "var first: bool = false\nvar again: bool = true\nvar p00");
    let r = run_with(&src, 41, placement("brush", two_frames())).unwrap();
    assert_eq!(var(&r[0], "first"), 1, "a drawn tile is dirty");
    assert_eq!(
        var(&r[40], "again"),
        0,
        "the same bytes again: nothing dirty"
    );
    let blank = ldh_ir::canvas::sum(&[0; 64]);
    assert_ne!(r[0].canvases.as_ref().unwrap()["pad"].sum, blank);
}

#[test]
fn a_frame_past_the_sprites_frames_stops_the_run() {
    let src = program("  stamp(pad, brush, 2, 0, 0)");
    let e = run_with(&src, 1, placement("brush", two_frames())).unwrap_err();
    assert!(format!("{e:?}").contains("Bounds"), "{e:?}");
}

/// The interpreter drew a sprite held in a place (its `Val::Asset` is the
/// same however the program reached it) while the cartridge could not, so
/// D-STAMP-SPRITE-HANDLE refuses it in the checker (08 Revision 1923), and
/// the interpreter takes no program the checker refused: it never draws.
#[test]
fn a_stamp_of_a_held_sprite_is_refused_before_the_interpreter_runs_it() {
    let src = program("  let s = brush\n  stamp(pad, s, 0, 0, 0)");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    assert!(
        checked
            .diagnostics
            .iter()
            .any(|d| d.code == ldh_diag::Code::StampSpriteHandle),
        "{:?}",
        checked.diagnostics
    );
    assert!(checked.runnable().is_none());
    assert!(Interp::new(&checked).is_err());
}

#[test]
fn a_sprite_the_run_was_given_no_sheet_for_still_stops_by_name() {
    let src = program("  stamp(pad, brush, 0, 0, 0)");
    let e = run_with(&src, 1, Placement::default()).unwrap_err();
    let text = format!("{e:?}");
    assert!(text.contains("stamp") && text.contains("brush"), "{text}");
}
