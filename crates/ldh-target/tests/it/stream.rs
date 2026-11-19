//! The camera streamer's geometry on the `dmg` profile (05 ▸ Camera and
//! streaming, ▸ Spawn points in maps): which map columns and rows the
//! 32 × 32 ring holds for a camera position, the lines a move gains and
//! their order, the writes that draw part of one and how much fits a
//! tick's room, and where the activation band and the despawn line lie on
//! each scrolled axis. Both executors call these, so the ROM's streamer
//! must give the same.

use ldh_target::stream::{Axis, Scrolls};
use ldh_target::{Target, Write};

fn dmg() -> &'static ldh_target::Profile {
    Target::Dmg.profile()
}

const BOTH: Scrolls = Scrolls { x: true, y: true };
const ACROSS: Scrolls = Scrolls { x: true, y: false };

#[test]
fn the_ring_starts_five_columns_behind_the_cameras_first() {
    let p = dmg();
    assert_eq!(p.ring_start(Axis::X, 0, 128), 0);
    assert_eq!(p.ring_start(Axis::X, 47, 128), 0, "column 5");
    assert_eq!(p.ring_start(Axis::X, 48, 128), 1, "column 6");
    assert_eq!(p.ring_start(Axis::X, 100, 128), 7, "column 12");
}

#[test]
fn the_ring_starts_five_rows_above_the_cameras_first() {
    let p = dmg();
    assert_eq!(p.ring_start(Axis::Y, 47, 64), 0, "row 5");
    assert_eq!(p.ring_start(Axis::Y, 48, 64), 1, "row 6");
    // 64 × 8 − 144 = 368, row 46: the ring holds 32 to 63.
    assert_eq!(p.ring_start(Axis::Y, 368, 64), 32);
}

#[test]
fn the_ring_never_runs_past_the_maps_far_edge() {
    // 128 × 8 − 160 = 864, column 108: the ring holds 96 to 127.
    assert_eq!(dmg().ring_start(Axis::X, 864, 128), 96);
    assert_eq!(dmg().ring_start(Axis::X, 864, 40), 8);
    assert_eq!(
        dmg().ring_start(Axis::Y, 400, 20),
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
    assert_eq!(p.ring_gains(Axis::X, 0, 1), vec![32]);
    assert_eq!(p.ring_gains(Axis::X, 0, 3), vec![32, 33, 34]);
    assert_eq!(p.ring_gains(Axis::X, 1, 0), vec![0]);
    assert_eq!(
        p.ring_gains(Axis::X, 5, 2),
        vec![4, 3, 2],
        "nearest the screen first"
    );
    assert_eq!(p.ring_gains(Axis::Y, 2, 4), vec![34, 35]);
    assert!(p.ring_gains(Axis::X, 3, 3).is_empty());
}

#[test]
fn a_move_past_the_whole_ring_redraws_it_once() {
    let p = dmg();
    assert_eq!(p.ring_gains(Axis::X, 0, 40), (40..72).collect::<Vec<_>>());
    assert_eq!(
        p.ring_gains(Axis::X, 40, 0),
        (0..32).rev().collect::<Vec<_>>()
    );
}

#[test]
fn a_column_is_one_byte_a_row_at_its_ring_column_and_rows() {
    let w = dmg().line_writes(Axis::X, 35, 0..17);
    assert_eq!(w.len(), 17);
    for (r, w) in w.iter().enumerate() {
        assert_eq!(
            *w,
            Write {
                address: 0x9800 + 32 * r as u16 + 3,
                length: 1
            }
        );
    }
    // Rows 30 to 33 of a taller map wrap to hardware rows 30, 31, 0, 1.
    let rows: Vec<u16> = dmg()
        .line_writes(Axis::X, 0, 30..34)
        .iter()
        .map(|w| (w.address - 0x9800) / 32)
        .collect();
    assert_eq!(rows, vec![30, 31, 0, 1]);
}

#[test]
fn a_row_is_one_run_or_two_where_the_hardware_row_wraps() {
    let p = dmg();
    assert_eq!(
        p.line_writes(Axis::Y, 3, 0..20),
        vec![Write {
            address: 0x9800 + 96,
            length: 20
        }]
    );
    // Columns 40 to 71 of row 35: hardware columns 8 to 31, then 0 to 7,
    // on hardware row 3.
    assert_eq!(
        p.line_writes(Axis::Y, 35, 40..72),
        vec![
            Write {
                address: 0x9800 + 96 + 8,
                length: 24
            },
            Write {
                address: 0x9800 + 96,
                length: 8
            },
        ]
    );
}

#[test]
fn a_columns_seventeen_rows_are_charged_102_and_its_header_8() {
    let p = dmg();
    let entries: Vec<_> = p
        .line_writes(Axis::X, 0, 0..17)
        .into_iter()
        .flat_map(|w| p.write_budget.shape(w))
        .collect();
    assert_eq!(p.write_budget.group(&entries).iter().sum::<u32>(), 110);
}

#[test]
fn a_column_is_split_by_cells_where_the_room_ends() {
    let p = dmg();
    assert_eq!(p.line_fit(Axis::X, 0, 0..17, 162), 17, "102 of 162");
    assert_eq!(p.line_fit(Axis::X, 0, 0..17, 60), 10, "six each");
    assert_eq!(p.line_fit(Axis::X, 0, 0..17, 5), 0);
}

#[test]
fn a_row_is_split_by_bytes_where_the_room_ends() {
    let p = dmg();
    assert_eq!(p.line_fit(Axis::Y, 3, 0..32, 37), 32, "32 + E");
    assert_eq!(p.line_fit(Axis::Y, 3, 0..32, 20), 15, "20 − E");
    // Two runs: 24 + E, then 8 + E, which 10 left cannot hold whole.
    assert_eq!(p.line_fit(Axis::Y, 35, 40..72, 39), 29);
    assert_eq!(p.line_fit(Axis::Y, 3, 0..32, 5), 0);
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
