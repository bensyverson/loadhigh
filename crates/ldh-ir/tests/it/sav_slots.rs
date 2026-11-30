//! A `game { save_slots: N }` layout (rulings ▸ Hundred-ninth round 1;
//! question 770 (b)): each slot's stride is the save RAM after the
//! header divided by N, so a rebuild that keeps N keeps every slot where
//! it was. And the write order that makes a torn save read as no save
//! (review rv165 F4): the slot's checksum zeroed first, the records, then
//! the checksum; a header started over zeroes its checksums before it
//! writes its own bytes.

use ldh_ir::sav::{self, Image, Layout, Record};

const SRAM: u32 = 8192;

fn rec(tag: u16, bytes: &[u8]) -> Record {
    (tag, bytes.to_vec())
}

#[test]
fn a_fixed_count_lays_slot_k_at_the_header_plus_k_times_the_bank_over_n() {
    let l = Layout::of(SRAM, Some(4), &[1, 2]).expect("the records fit");
    assert_eq!(l.slots, 4);
    let header = sav::HEADER_FIXED + 2 * 4;
    assert_eq!(l.header_len(), header);
    assert_eq!(u32::from(l.stride), (SRAM - u32::from(header)) / 4);
    for k in 0..4u8 {
        assert_eq!(l.slot_at(k), Some(header + u16::from(k) * l.stride));
    }
    assert_eq!(l.slot_at(4), None);
}

#[test]
fn no_count_keeps_the_derived_layout() {
    assert_eq!(Layout::of(SRAM, None, &[1, 2]), Layout::new(SRAM, &[1, 2]));
}

#[test]
fn a_fixed_layout_does_not_move_when_the_saved_set_grows() {
    let small = Layout::of(SRAM, Some(3), &[1]).unwrap();
    let grown = Layout::of(SRAM, Some(3), &[1, 50, 7]).unwrap();
    assert_eq!(small, grown);
}

#[test]
fn a_saved_set_past_the_stride_has_no_fixed_layout() {
    // 255 slots of (8192 − 8 − 510) / 255 = 30 bytes; 4 + 40 + 2 = 46.
    assert_eq!(Layout::of(SRAM, Some(255), &[40]), None);
    assert_eq!(Layout::of(SRAM, Some(0), &[1]), None, "no slot at all");
}

#[test]
fn the_most_slots_a_saved_set_fits_is_the_derived_count() {
    let lens = [100u16, 20];
    let most = Layout::new(SRAM, &lens).unwrap().slots;
    assert!(most < 255);
    assert!(Layout::of(SRAM, Some(most), &lens).is_some());
    assert_eq!(Layout::of(SRAM, Some(most + 1), &lens), None);
    assert_eq!(Layout::most_slots(SRAM, &lens), most);
}

#[test]
fn a_slot_under_a_fixed_stride_writes_its_records_alone() {
    let l = Layout::of(SRAM, Some(2), &[1]).unwrap();
    let mut img = Image::blank(SRAM);
    assert!(img.save(l, 1, &[rec(9, &[42])]));
    let at = usize::from(l.slot_at(1).unwrap());
    let b = img.bytes();
    assert_eq!(&b[at..at + 7], &[9, 0, 1, 0, 42, 0, 0]);
    assert!(
        b[at + 7..at + usize::from(l.stride)]
            .iter()
            .all(|&x| x == sav::BLANK),
        "the stride past the end tag is left as it was"
    );
    let s = usize::from(sav::HEADER_FIXED) + 2;
    assert_eq!(
        u16::from_le_bytes([b[s], b[s + 1]]),
        sav::checksum(&b[at..at + 7]),
        "the checksum covers the records through the end tag"
    );
    assert_eq!(img.restore(1), Some(vec![rec(9, &[42])]));
}

#[test]
fn a_rebuild_with_a_grown_saved_set_keeps_slot_1_when_n_is_kept() {
    let old = Layout::of(SRAM, Some(3), &[1]).unwrap();
    let mut img = Image::blank(SRAM);
    assert!(img.save(old, 1, &[rec(9, &[42])]));
    let new = Layout::of(SRAM, Some(3), &[1, 2]).unwrap();
    assert!(img.save(new, 0, &[rec(9, &[1]), rec(10, &[2, 3])]));
    assert_eq!(img.restore(1), Some(vec![rec(9, &[42])]), "slot 1 kept");
    assert_eq!(img.restore(0), Some(vec![rec(9, &[1]), rec(10, &[2, 3])]));
}

#[test]
fn a_slot_past_the_first_bank_saves_and_restores() {
    let l = Layout::of(32768, Some(4), &[1, 2]).unwrap();
    assert_eq!(l.stride, 8188);
    assert_eq!(u32::from(l.slot_at(1).unwrap()), 8204);
    let mut img = Image::blank(32768);
    assert!(img.save(l, 1, &[rec(9, &[42]), rec(10, &[1, 2])]));
    let at = usize::from(l.slot_at(1).unwrap());
    assert_eq!(
        &img.bytes()[at..at + 13],
        &[9, 0, 1, 0, 42, 10, 0, 2, 0, 1, 2, 0, 0],
        "the slot begins in the second bank, $A00C of it"
    );
    assert_eq!(img.restore(1), Some(vec![rec(9, &[42]), rec(10, &[1, 2])]));
    assert!(!img.has_save(2));
}

/// The record's value begins at 20 and is 8,177 bytes: its 8,172nd byte is
/// the last of bank 0 and the next bank 1's first.
#[test]
fn a_record_that_straddles_a_bank_boundary_restores() {
    let mut value = vec![0u8; 8177];
    value[8171] = 0xAB;
    value[8172] = 0xCD;
    let l = Layout::of(32768, Some(4), &[8177]).unwrap();
    let mut img = Image::blank(32768);
    assert!(
        img.save(l, 0, &[rec(9, &value)]),
        "a 16-pattern-sized record crosses a bank"
    );
    assert_eq!(
        &img.bytes()[8191..8193],
        &[0xAB, 0xCD],
        "the last byte of bank 0 and the first of bank 1"
    );
    assert_eq!(img.restore(0), Some(vec![rec(9, &value)]));
}

/// An 8 KiB build's save in a 32 KiB battery: the header's own stride places
/// its slots, so the third still restores where it was written.
#[test]
fn a_slot_lies_where_its_header_says_in_a_bigger_image() {
    let old = Layout::of(8192, Some(4), &[1, 2]).unwrap();
    let mut img = Image::blank(32768);
    assert!(img.save(old, 3, &[rec(9, &[7])]));
    assert_eq!(u32::from(old.slot_at(3).unwrap()), 6148);
    assert_eq!(img.restore(3), Some(vec![rec(9, &[7])]));
}

#[test]
fn an_image_grows_or_shrinks_to_the_save_ram_it_is_given() {
    let old = Image::blank(8192);
    assert_eq!(old.bytes().len(), 8192);
    let grown = old.resized(32768);
    assert_eq!(grown.bytes().len(), 32768);
    assert!(grown.bytes()[8192..].iter().all(|&b| b == sav::BLANK));
    let cut = grown.resized(8192);
    assert_eq!(cut.bytes().len(), 8192);
}

#[test]
fn a_slot_whose_records_reach_no_end_tag_holds_no_save() {
    let l = Layout::of(SRAM, Some(2), &[1]).unwrap();
    let mut img = Image::blank(SRAM);
    img.save(l, 0, &[rec(9, &[42])]);
    let mut bytes = img.bytes().to_vec();
    let at = usize::from(l.slot_at(0).unwrap());
    bytes[at + 5] = 0xFF; // the end tag
    let sum = sav::checksum(&bytes[at..at + 7]).to_le_bytes();
    bytes[8..10].copy_from_slice(&sum);
    let img = Image::from_bytes(bytes);
    assert!(!img.has_save(0));
}

/// The bytes `img` holds after the first `n` of `writes`.
fn cut(img: &Image, writes: &[(usize, u8)], n: usize) -> Image {
    let mut bytes = img.bytes().to_vec();
    for &(at, b) in &writes[..n] {
        bytes[at] = b;
    }
    Image::from_bytes(bytes)
}

/// Every prefix of a save's writes: each slot restores as before, as
/// after, or as no save.
fn every_cut_is_old_new_or_none(before: &Image, layout: Layout, slot: u8, records: &[Record]) {
    let writes = before.writes(layout, slot, records).expect("a save");
    let mut after = before.clone();
    assert!(after.save(layout, slot, records));
    assert_eq!(
        &cut(before, &writes, writes.len()),
        &after,
        "the writes are the save"
    );
    for n in 0..=writes.len() {
        let torn = cut(before, &writes, n);
        for k in 0..=layout.slots {
            let got = torn.restore(k);
            assert!(
                got.is_none() || got == before.restore(k) || got == after.restore(k),
                "slot {k} after {n} of {} writes restored as {got:?}",
                writes.len()
            );
        }
    }
}

#[test]
fn a_save_cut_anywhere_reads_as_the_old_save_the_new_or_none() {
    let l = Layout::new(SRAM, &[2, 1]).unwrap();
    let mut before = Image::blank(SRAM);
    assert!(before.save(l, 0, &[rec(0x1111, &[1, 0]), rec(0x2222, &[5])]));
    assert!(before.save(l, 1, &[rec(0x1111, &[9, 9]), rec(0x2222, &[9])]));
    every_cut_is_old_new_or_none(&before, l, 0, &[rec(0x1111, &[0, 1]), rec(0x2222, &[6])]);
}

#[test]
fn a_header_started_over_and_cut_anywhere_reads_as_old_new_or_none() {
    let old = Layout::new(SRAM, &[1]).unwrap();
    let mut before = Image::blank(SRAM);
    assert!(before.save(old, 0, &[rec(9, &[1])]));
    assert!(before.save(old, 1, &[rec(9, &[2])]));
    let new = Layout::of(SRAM, Some(2), &[1, 1]).unwrap();
    every_cut_is_old_new_or_none(&before, new, 1, &[rec(9, &[3]), rec(10, &[4])]);
}

#[test]
fn the_slot_checksum_is_zeroed_before_any_record_byte() {
    let l = Layout::new(SRAM, &[1]).unwrap();
    let mut before = Image::blank(SRAM);
    assert!(before.save(l, 2, &[rec(9, &[1])]));
    let writes = before.writes(l, 2, &[rec(9, &[2])]).unwrap();
    let s = usize::from(sav::HEADER_FIXED) + 4;
    assert_eq!(&writes[..2], &[(s, 0), (s + 1, 0)]);
    let last: Vec<usize> = writes[writes.len() - 2..].iter().map(|w| w.0).collect();
    assert_eq!(last, vec![s, s + 1], "the checksum is the last write");
}

/// Review rv-save F1: the music app was `sram: 8192, save_slots: 4` until
/// 0ee53410 made it `sram: 32768, save_slots: 4`, which moved its stride
/// from 2,044 to 8,188. A player's four songs saved by the old build still
/// restore (the reader takes the header's layout), but the new build's
/// first save, of any slot, starts the header over and zeroes the other
/// three slots' checksums: three songs lost. The same holds for any game
/// that moves from 8 KiB to 32 KiB, or for a 32 KiB game saved by a build
/// before 0ee53410 (its stride was the first bank's).
#[test]
#[ignore = "red probe (issue Found in: 6ivWNQ was found in EMRlIt): review rv-save F1, a 32 KiB rebuild's first save empties an older build's other slots"]
fn a_rebuild_onto_32k_keeps_an_older_builds_other_slots_when_it_saves_one() {
    let lens = [1u16, 2];
    let old = Layout::of(8192, Some(4), &lens).unwrap();
    let new = Layout::of(32768, Some(4), &lens).unwrap();
    let mut img = Image::blank(8192);
    for k in 0..4u8 {
        assert!(img.save(old, k, &[rec(9, &[k]), rec(10, &[k, k])]));
    }
    let mut img = img.resized(32768);
    assert!(
        img.has_save(3),
        "the old build's songs restore under the new build"
    );
    assert!(img.save(new, 0, &[rec(9, &[40]), rec(10, &[40, 40])]));
    for k in 1..4u8 {
        assert_eq!(
            img.restore(k),
            Some(vec![rec(9, &[k]), rec(10, &[k, k])]),
            "slot {k}, saved by the old build and not touched, is still the player's"
        );
    }
}
