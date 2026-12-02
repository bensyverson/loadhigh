//! The note table, held to the vendored include.

use ldh_music::NOTE_TABLE;

#[test]
fn the_note_table_is_the_vendored_hugetracker_table() {
    let text = include_str!("../../../ldh-gb/src/hugedriver/hUGE_note_table.inc");
    let vendored: Vec<u16> = text
        .lines()
        .filter_map(|l| l.strip_prefix("dw "))
        .map(|n| n.trim().parse().unwrap())
        .collect();
    assert_eq!(vendored.len(), 72);
    assert_eq!(vendored, NOTE_TABLE);
}
