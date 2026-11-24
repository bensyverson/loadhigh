//! The camera streamer's geometry on the `dmg` profile (05 ▸ Camera and
//! streaming, ▸ Spawn points in maps): which map columns and rows the
//! 32 × 32 ring holds for a camera position, the lines a move gains and
//! their order, the writes that draw part of one and how much fits a
//! tick's room, and where the activation band and the despawn line lie on
//! each scrolled axis. Both executors call these, so the ROM's streamer
//! must give the same.

use ldh_target::Target;
use ldh_target::stream::{Axis, CellTiles, Scrolls};

fn dmg() -> &'static ldh_target::Profile {
    Target::Dmg.profile()
}

fn line_writes(
    p: &ldh_target::Profile,
    axis: Axis,
    index: u16,
    cells: std::ops::Range<u16>,
) -> Vec<ldh_target::Write> {
    p.line_writes(axis, index, cells, CellTiles::ONE)
        .into_iter()
        .map(|w| w.write)
        .collect()
}

const BOTH: Scrolls = Scrolls { x: true, y: true };
const ACROSS: Scrolls = Scrolls { x: true, y: false };

#[test]
fn the_ring_starts_five_columns_behind_the_cameras_first() {
    let p = dmg();
    assert_eq!(p.ring_start(Axis::X, 0, 128, CellTiles::ONE), 0);
    assert_eq!(
        p.ring_start(Axis::X, 47, 128, CellTiles::ONE),
        0,
        "column 5"
    );
    assert_eq!(
        p.ring_start(Axis::X, 48, 128, CellTiles::ONE),
        1,
        "column 6"
    );
    assert_eq!(
        p.ring_start(Axis::X, 100, 128, CellTiles::ONE),
        7,
        "column 12"
    );
}

#[test]
fn a_cell_16_rings_sixteen_cells_and_starts_five_tiles_behind_the_camera() {
    let p = dmg();
    assert_eq!(p.ring_cells(Axis::X, CellTiles::TWO), 16);
    assert_eq!(p.ring_cells(Axis::Y, CellTiles::ONE), 32);
    // The cell holding the pixel five tiles (40 px) behind the camera's
    // first: 40..55 is cell 2, 56..71 cell 3.
    assert_eq!(p.ring_start(Axis::X, 0, 40, CellTiles::TWO), 0);
    assert_eq!(p.ring_start(Axis::X, 55, 40, CellTiles::TWO), 0);
    assert_eq!(p.ring_start(Axis::X, 56, 40, CellTiles::TWO), 1);
    // A 40-cell map's last ring start is 24; the map is 640 px wide and
    // the camera holds at 480.
    assert_eq!(p.ring_start(Axis::X, 480, 40, CellTiles::TWO), 24);
}

#[test]
fn a_cell_16_move_gains_cell_lines_in_the_order_the_camera_meets_them() {
    let p = dmg();
    assert_eq!(p.ring_gains(Axis::X, 0, 1, CellTiles::TWO), vec![16]);
    assert_eq!(p.ring_gains(Axis::X, 1, 0, CellTiles::TWO), vec![0]);
    assert_eq!(p.ring_gains(Axis::Y, 2, 4, CellTiles::TWO), vec![18, 19]);
    assert_eq!(
        p.ring_gains(Axis::X, 0, 40, CellTiles::TWO),
        (40..56).collect::<Vec<_>>()
    );
}

#[test]
fn a_cell_16_column_writes_two_tiles_on_each_of_a_cells_two_rows() {
    let p = dmg();
    let w = p.line_writes(Axis::X, 5, 0..2, CellTiles::TWO);
    assert_eq!(w.len(), 4);
    // Cell column 5 is hardware columns 10 and 11; its cell rows 0 and 1
    // are hardware rows 0, 1 and 2, 3.
    for (i, lw) in w.iter().enumerate() {
        assert_eq!(lw.write.length, 2);
        assert_eq!(lw.cell, (i / 2) as u16);
        assert_eq!(lw.cells, 1);
        assert_eq!(lw.row, (i % 2) as u8);
        assert_eq!(lw.write.address, 0x9800 + 32 * i as u16 + 10);
    }
}

#[test]
fn a_cell_16_row_writes_two_two_byte_runs_a_cell_and_wraps_at_sixteen_cells() {
    let p = dmg();
    // Row cell 3, its cells 0 to 2: hardware row 6, columns 0..5.
    let w = p.line_writes(Axis::Y, 3, 0..3, CellTiles::TWO);
    assert_eq!(w.len(), 2);
    assert_eq!(w[0].write.address, 0x9800 + 6 * 32);
    assert_eq!(w[0].write.length, 6);
    assert_eq!(w[0].cell, 0);
    assert_eq!(w[0].cells, 3);
    assert_eq!(w[1].write.address, 0x9800 + 7 * 32);
    // Cells 5 to 20 cross the hardware row's 32 columns at cell 16: 10..31
    // (22 bytes), then 0..9 (10 bytes), on each of the cell's two rows.
    let w = p.line_writes(Axis::Y, 3, 5..21, CellTiles::TWO);
    assert_eq!(w.len(), 4);
    assert_eq!(
        (w[0].write.address, w[0].write.length),
        (0x9800 + 6 * 32 + 10, 22)
    );
    assert_eq!((w[0].cell, w[0].cells), (5, 11));
    assert_eq!(
        (w[1].write.address, w[1].write.length),
        (0x9800 + 6 * 32, 10)
    );
    assert_eq!((w[1].cell, w[1].cells), (16, 5));
    assert_eq!(w[2].write.address, 0x9800 + 7 * 32 + 10);
    assert_eq!(w[3].write.address, 0x9800 + 7 * 32);
}

#[test]
fn a_cell_16_line_is_split_by_cells_where_the_room_ends() {
    let p = dmg();
    // A cell of a column is two 2-byte entries, 14 charged: 170 holds 12.
    assert_eq!(p.line_fit(Axis::X, 0, 0..16, 170, CellTiles::TWO), 12);
    assert_eq!(p.line_fit(Axis::X, 0, 0..16, 168, CellTiles::TWO), 12);
    assert_eq!(p.line_fit(Axis::X, 0, 0..16, 153, CellTiles::TWO), 10);
    // A cell row is two runs of two bytes a cell: 16 cells charge 74.
    assert_eq!(p.line_fit(Axis::Y, 3, 0..16, 170, CellTiles::TWO), 16);
    assert_eq!(p.line_fit(Axis::Y, 3, 0..16, 73, CellTiles::TWO), 15);
    assert_eq!(p.line_fit(Axis::Y, 3, 0..16, 10, CellTiles::TWO), 0);
}

#[test]
fn the_ring_starts_five_rows_above_the_cameras_first() {
    let p = dmg();
    assert_eq!(p.ring_start(Axis::Y, 47, 64, CellTiles::ONE), 0, "row 5");
    assert_eq!(p.ring_start(Axis::Y, 48, 64, CellTiles::ONE), 1, "row 6");
    // 64 × 8 − 144 = 368, row 46: the ring holds 32 to 63.
    assert_eq!(p.ring_start(Axis::Y, 368, 64, CellTiles::ONE), 32);
}

#[test]
fn the_ring_never_runs_past_the_maps_far_edge() {
    // 128 × 8 − 160 = 864, column 108: the ring holds 96 to 127.
    assert_eq!(dmg().ring_start(Axis::X, 864, 128, CellTiles::ONE), 96);
    assert_eq!(dmg().ring_start(Axis::X, 864, 40, CellTiles::ONE), 8);
    assert_eq!(
        dmg().ring_start(Axis::Y, 400, 20, CellTiles::ONE),
        0,
        "a map the hardware holds whole"
    );
}

#[test]
fn a_map_is_ringed_only_on_an_axis_longer_than_the_hardware_map() {
    let p = dmg();
    assert!(!p.ringed(Axis::X, 32));
    assert!(p.ringed(Axis::X, 33));
    assert!(p.ringed(Axis::Y, 33));
}

#[test]
fn a_map_scrolls_on_each_axis_longer_than_the_screen() {
    let p = dmg();
    assert_eq!(p.scrolls(20, 18), Scrolls { x: false, y: false });
    assert_eq!(p.scrolls(21, 18), ACROSS);
    assert_eq!(p.scrolls(20, 19), Scrolls { x: false, y: true });
    assert_eq!(p.scrolls(128, 64), BOTH);
}

#[test]
fn a_move_gains_the_lines_entering_the_ring_in_the_order_the_camera_meets_them() {
    let p = dmg();
    assert_eq!(p.ring_gains(Axis::X, 0, 1, CellTiles::ONE), vec![32]);
    assert_eq!(
        p.ring_gains(Axis::X, 0, 3, CellTiles::ONE),
        vec![32, 33, 34]
    );
    assert_eq!(p.ring_gains(Axis::X, 1, 0, CellTiles::ONE), vec![0]);
    assert_eq!(
        p.ring_gains(Axis::X, 5, 2, CellTiles::ONE),
        vec![4, 3, 2],
        "nearest the screen first"
    );
    assert_eq!(p.ring_gains(Axis::Y, 2, 4, CellTiles::ONE), vec![34, 35]);
    assert!(p.ring_gains(Axis::X, 3, 3, CellTiles::ONE).is_empty());
}

#[test]
fn a_move_past_the_whole_ring_redraws_it_once() {
    let p = dmg();
    assert_eq!(
        p.ring_gains(Axis::X, 0, 40, CellTiles::ONE),
        (40..72).collect::<Vec<_>>()
    );
    assert_eq!(
        p.ring_gains(Axis::X, 40, 0, CellTiles::ONE),
        (0..32).rev().collect::<Vec<_>>()
    );
}

#[test]
fn a_column_is_one_byte_a_row_at_its_ring_column_and_rows() {
    let w = line_writes(dmg(), Axis::X, 35, 0..17);
    assert_eq!(w.len(), 17);
    for (r, w) in w.iter().enumerate() {
        assert_eq!(
            *w,
            ldh_target::Write {
                address: 0x9800 + 32 * r as u16 + 3,
                length: 1
            }
        );
    }
    // Rows 30 to 33 of a taller map wrap to hardware rows 30, 31, 0, 1.
    let rows: Vec<u16> = line_writes(dmg(), Axis::X, 0, 30..34)
        .iter()
        .map(|w| (w.address - 0x9800) / 32)
        .collect();
    assert_eq!(rows, vec![30, 31, 0, 1]);
}

#[test]
fn a_row_is_one_run_or_two_where_the_hardware_row_wraps() {
    let p = dmg();
    assert_eq!(
        line_writes(p, Axis::Y, 3, 0..20),
        vec![ldh_target::Write {
            address: 0x9800 + 96,
            length: 20
        }]
    );
    // Columns 40 to 71 of row 35: hardware columns 8 to 31, then 0 to 7,
    // on hardware row 3.
    assert_eq!(
        line_writes(p, Axis::Y, 35, 40..72),
        vec![
            ldh_target::Write {
                address: 0x9800 + 96 + 8,
                length: 24
            },
            ldh_target::Write {
                address: 0x9800 + 96,
                length: 8
            },
        ]
    );
}

#[test]
fn a_columns_seventeen_rows_are_charged_102_and_its_header_8() {
    let p = dmg();
    let entries: Vec<_> = line_writes(p, Axis::X, 0, 0..17)
        .into_iter()
        .flat_map(|w| p.write_budget.shape(w))
        .collect();
    assert_eq!(p.write_budget.group(&entries).iter().sum::<u32>(), 110);
}

#[test]
fn a_column_is_split_by_cells_where_the_room_ends() {
    let p = dmg();
    assert_eq!(
        p.line_fit(Axis::X, 0, 0..17, 162, CellTiles::ONE),
        17,
        "102 of 162"
    );
    assert_eq!(
        p.line_fit(Axis::X, 0, 0..17, 60, CellTiles::ONE),
        10,
        "six each"
    );
    assert_eq!(p.line_fit(Axis::X, 0, 0..17, 5, CellTiles::ONE), 0);
}

#[test]
fn a_row_is_split_by_bytes_where_the_room_ends() {
    let p = dmg();
    assert_eq!(
        p.line_fit(Axis::Y, 3, 0..32, 37, CellTiles::ONE),
        32,
        "32 + E"
    );
    assert_eq!(
        p.line_fit(Axis::Y, 3, 0..32, 20, CellTiles::ONE),
        15,
        "20 − E"
    );
    // Two runs: 24 + E, then 8 + E, which 10 left cannot hold whole.
    assert_eq!(p.line_fit(Axis::Y, 35, 40..72, 39, CellTiles::ONE), 29);
    assert_eq!(p.line_fit(Axis::Y, 3, 0..32, 5, CellTiles::ONE), 0);
}

#[test]
fn the_band_reaches_two_tiles_past_the_screens_left_and_right_edges() {
    let p = dmg();
    let at = |cx, x| p.in_band(ACROSS, (cx, 0), (x, 400), (8, 8));
    assert!(at(0, 168), "column 21 overlaps 160..176");
    assert!(!at(0, 176), "column 22 starts at the band's end");
    assert!(at(8, 176));
    assert!(at(100, 80), "ends at 88, past 84");
    assert!(!at(100, 76), "ends at 84");
    assert!(at(0, 0));
}

#[test]
fn the_band_reaches_two_tiles_past_the_screens_top_and_bottom_edges() {
    let p = dmg();
    let at = |cy, y| p.in_band(BOTH, (0, cy), (0, y), (8, 8));
    assert!(at(0, 152), "row 19 overlaps 144..160");
    assert!(!at(0, 160));
    assert!(at(100, 80));
    assert!(!at(100, 76));
}

#[test]
fn an_actor_wholly_four_tiles_past_either_edge_is_despawned() {
    let p = dmg();
    let gone = |cx, x| p.despawns(ACROSS, (cx, 0), (x, 0), (16, 16));
    assert!(gone(100, 52), "right edge at 68");
    assert!(!gone(100, 53));
    assert!(!gone(0, 0));
    assert!(gone(0, 192), "left edge at 160 + 32");
    assert!(!gone(0, 191));
}

#[test]
fn an_actor_far_below_or_above_despawns_only_where_the_map_scrolls_down() {
    let p = dmg();
    assert!(p.despawns(BOTH, (0, 0), (0, 176), (16, 16)), "144 + 32");
    assert!(!p.despawns(BOTH, (0, 0), (0, 175), (16, 16)));
    assert!(p.despawns(BOTH, (0, 100), (0, 52), (16, 16)));
    assert!(!p.despawns(ACROSS, (0, 0), (0, 400), (16, 16)));
}

#[test]
fn the_screen_shows_the_lines_from_its_first_pixel_to_its_last() {
    let p = dmg();
    assert_eq!(p.shown_lines(Axis::X, 0, 128), 0..20);
    assert_eq!(p.shown_lines(Axis::X, 4, 128), 0..21);
    assert_eq!(p.shown_lines(Axis::Y, 8, 64), 1..19);
    assert_eq!(p.shown_lines(Axis::X, 864, 128), 108..128);
}

/// The ROM's spawn points read the band as a range of camera positions
/// and the despawn line as two offsets from the camera (leaf wahleh):
/// both say what `in_band` and `despawns` say, at every camera and
/// coordinate near them.
#[test]
fn the_band_as_camera_positions_and_the_despawn_line_as_offsets_agree_with_the_tests() {
    let p = dmg();
    for (axis, scrolls, len) in [
        (Axis::X, ACROSS, 8),
        (Axis::Y, BOTH, 16),
        (Axis::X, BOTH, 24),
    ] {
        for at in [0i64, 8, 96, 168, 176, 400] {
            let span = p.band_span(axis, at, len);
            for cam in 0..600 {
                let (c, a) = match axis {
                    Axis::X => ((cam, 0), (at, 0)),
                    Axis::Y => ((0, cam), (0, at)),
                };
                assert_eq!(
                    span.contains(&cam),
                    p.in_band(scrolls, c, a, (len, len)),
                    "{axis:?} band: camera {cam}, at {at}, len {len}"
                );
            }
        }
        let (behind, ahead) = p.despawn_reach(axis, len);
        for cam in [0i64, 50, 300] {
            for at in -400..800 {
                let (c, a) = match axis {
                    Axis::X => ((cam, 0), (at, 0)),
                    Axis::Y => ((0, cam), (0, at)),
                };
                let only = Scrolls {
                    x: axis == Axis::X,
                    y: axis == Axis::Y,
                };
                assert_eq!(
                    at <= cam - behind || at >= cam + ahead,
                    p.despawns(only, c, a, (len, len)),
                    "{axis:?} despawn: camera {cam}, at {at}, len {len}"
                );
            }
        }
    }
}
