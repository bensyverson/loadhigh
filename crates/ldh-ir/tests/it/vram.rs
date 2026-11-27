//! Where a tile id's data lies on the DMG with LCDC bit 4 clear
//! (06 ▸ Memory layout ▸ VRAM, Revision 1927): objects at `$8000`, the
//! background's ids 0 to 127 at `$9000` and 128 to 255 at `$8800`.

use ldh_ir::lir::{background_address, background_runs, object_address};

#[test]
fn the_backgrounds_low_ids_lie_at_9000_and_its_high_ids_at_8800() {
    assert_eq!(background_address(0), 0x9000);
    assert_eq!(background_address(1), 0x9010);
    assert_eq!(background_address(127), 0x97F0);
    assert_eq!(background_address(128), 0x8800);
    assert_eq!(background_address(255), 0x8FF0);
}

#[test]
fn an_objects_id_lies_at_8000_whatever_the_background_holds() {
    assert_eq!(object_address(0), 0x8000);
    assert_eq!(object_address(127), 0x87F0);
    assert_eq!(object_address(128), 0x8800);
    assert_eq!(object_address(255), 0x8FF0);
}

#[test]
fn a_range_that_crosses_ids_127_and_128_is_two_runs() {
    assert_eq!(background_runs(1, 10), vec![(0x9010, 0, 10)]);
    assert_eq!(background_runs(128, 4), vec![(0x8800, 0, 4)]);
    assert_eq!(
        background_runs(120, 16),
        vec![(0x9780, 0, 8), (0x8800, 8, 8)]
    );
    assert_eq!(background_runs(5, 0), vec![]);
    assert_eq!(
        background_runs(0, 256),
        vec![(0x9000, 0, 128), (0x8800, 128, 128)]
    );
}
