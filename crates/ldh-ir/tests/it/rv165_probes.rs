//! Review rv165's probes of the `.sav` format (sav.rs).

use ldh_ir::sav::{self, Image, Layout};

/// Both writers (Image::save and ldh-gb saves.asm ▸ SaveSlot) wrote a
/// slot's region first and its checksum last, with no invalidation
/// between, and the checksum is a plain byte sum. A save cut off by power
/// loss after some of its bytes left the old checksum, which passed
/// whenever the bytes written so far changed the sum by nothing: here the
/// first var's two bytes swap (u16 1 to 256) and the second var changes
/// after them, and the save is cut between the two. The slot then
/// restored a mix of the new first var and the old second, as a good
/// save. (The cut is now taken from the writes themselves, in the order
/// both writers make them, `Image::writes`; it was the region's first six
/// bytes laid over the old image, the order before the fix.)
#[test]
fn rv165_a_torn_save_is_not_a_good_save() {
    let lens = [2u16, 1];
    let layout = Layout::new(8192, &lens).unwrap();
    let old = vec![(0x1111, vec![1, 0]), (0x2222, vec![5])];
    let new = vec![(0x1111, vec![0, 1]), (0x2222, vec![6])];
    let mut before = Image::blank(8192);
    assert!(before.save(layout, 0, &old));
    // Cut after the first record (4 head bytes + 2 value bytes).
    let at = usize::from(layout.slot_at(0).unwrap());
    let writes = before.writes(layout, 0, &new).unwrap();
    let n = 1 + writes.iter().position(|w| w.0 == at + 5).unwrap();
    let mut torn = before.bytes().to_vec();
    for &(a, b) in &writes[..n] {
        torn[a] = b;
    }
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
