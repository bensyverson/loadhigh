//! Review rv165's probes of the `.sav` format (sav.rs).

use ldh_ir::sav::{self, Image, Layout};

/// Both writers (Image::save and ldh-gb saves.asm ▸ SaveSlot) write a
/// slot's region first and its checksum last, with no invalidation
/// between, and the checksum is a plain byte sum. A save cut off by power
/// loss after some of its bytes leaves the old checksum, which passes
/// whenever the bytes written so far changed the sum by nothing: here the
/// first var's two bytes swap (u16 1 to 256) and the second var changes
/// after them, and the save is cut between the two. The slot then
/// restores a mix of the new first var and the old second, as a good
/// save.
#[test]
#[ignore = "rv165 red probe: a torn save passes the checksum and restores a mix of two saves"]
fn rv165_a_torn_save_is_not_a_good_save() {
    let lens = [2u16, 1];
    let layout = Layout::new(8192, &lens).unwrap();
    let old = vec![(0x1111, vec![1, 0]), (0x2222, vec![5])];
    let new = vec![(0x1111, vec![0, 1]), (0x2222, vec![6])];
    let mut before = Image::blank(8192);
    assert!(before.save(layout, 0, &old));
    let mut after = before.clone();
    assert!(after.save(layout, 0, &new));
    // The write order: the region's bytes from its start, then the
    // checksum. Cut after the first record (4 head bytes + 2 value bytes).
    let at = usize::from(layout.slot_at(0).unwrap());
    let mut torn = before.bytes().to_vec();
    torn[at..at + 6].copy_from_slice(&after.bytes()[at..at + 6]);
    let torn = Image::from_bytes(torn);
    let got = torn.restore(0);
    assert!(
        got.is_none() || got == Some(old.clone()) || got == Some(new.clone()),
        "a torn save restored as {got:?}"
    );
}

/// The checksum is order-blind: two records' values swapped in place
/// keep it, so a slot whose bytes are moved about reads as good. (A
/// property of the format, not of a write; shown for the record.)
#[test]
fn rv165_the_checksum_is_a_plain_sum() {
    assert_eq!(sav::checksum(&[1, 2, 3]), sav::checksum(&[3, 2, 1]));
}
