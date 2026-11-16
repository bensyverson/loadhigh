//! The camera streamer's geometry on the `dmg` profile (05 ▸ Camera and
//! streaming, ▸ Spawn points in maps): which map columns the 32-column
//! ring holds for a camera position, the columns a move gains, the writes
//! that draw one, and where the activation band and the despawn line lie.
//! Both executors call these, so the ROM's streamer must give the same.

use ldh_target::{Target, Write};

fn dmg() -> &'static ldh_target::Profile {
    Target::Dmg.profile()
}

#[test]
fn the_ring_starts_five_columns_behind_the_cameras_first() {
    let p = dmg();
    assert_eq!(p.ring_start(0, 128), 0);
    assert_eq!(p.ring_start(47, 128), 0, "column 5");
    assert_eq!(p.ring_start(48, 128), 1, "column 6");
    assert_eq!(p.ring_start(100, 128), 7, "column 12");
}

#[test]
fn the_ring_never_runs_past_the_maps_right_edge() {
    // 128 × 8 − 160 = 864, column 108: the ring holds 96 to 127.
    assert_eq!(dmg().ring_start(864, 128), 96);
    assert_eq!(dmg().ring_start(864, 40), 8);
}

#[test]
fn a_move_gains_the_columns_entering_the_ring_left_to_right() {
    let p = dmg();
    assert_eq!(p.ring_gains(0, 1), 32..33);
    assert_eq!(p.ring_gains(0, 3), 32..35);
    assert_eq!(p.ring_gains(1, 0), 0..1);
    assert_eq!(p.ring_gains(5, 2), 2..5);
    assert!(p.ring_gains(3, 3).is_empty());
}

#[test]
fn a_move_past_the_whole_ring_redraws_it_once() {
    let p = dmg();
    assert_eq!(p.ring_gains(0, 40), 40..72);
    assert_eq!(p.ring_gains(40, 0), 0..32);
}

#[test]
fn a_column_is_one_byte_a_row_at_its_ring_column() {
    let w = dmg().column_writes(35, 17);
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
}

#[test]
fn a_columns_seventeen_rows_are_charged_102_and_its_header_8() {
    let p = dmg();
    let entries: Vec<_> = p
        .column_writes(0, 17)
        .into_iter()
        .flat_map(|w| p.write_budget.shape(w))
        .collect();
    assert_eq!(p.write_budget.group(&entries).iter().sum::<u32>(), 110);
}

#[test]
fn the_band_reaches_two_tiles_past_the_screens_right_edge() {
    let p = dmg();
    assert!(p.in_band(0, 168, 8), "column 21 overlaps 160..176");
    assert!(!p.in_band(0, 176, 8), "column 22 starts at the band's end");
    assert!(p.in_band(8, 176, 8));
}

#[test]
fn the_band_reaches_two_tiles_behind_the_screens_left_edge() {
    let p = dmg();
    assert!(p.in_band(100, 80, 8), "ends at 88, past 84");
    assert!(!p.in_band(100, 76, 8), "ends at 84");
    assert!(p.in_band(0, 0, 8));
}

#[test]
fn an_actor_wholly_four_tiles_behind_the_left_edge_is_despawned() {
    let p = dmg();
    assert!(p.behind(100, 68));
    assert!(!p.behind(100, 69));
    assert!(!p.behind(0, 0));
}
