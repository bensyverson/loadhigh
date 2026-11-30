//! The `.sav` format (05 ▸ Save/SRAM, Revision 690; rulings ▸
//! Hundred-seventh round 5): one definition the interpreter's save memory
//! and the ROM's save code share. A header (magic, edition, slot count,
//! stride, a checksum per slot), then each slot a run of tagged records
//! ending with tag 0.

use ldh_ir::ast::{Glyph, Glyphs};
use ldh_ir::sav::{self, Image, Layout};

const SRAM: u32 = 8192;

fn layout(lens: &[u16]) -> Layout {
    Layout::new(SRAM, lens).expect("a slot fits")
}

fn rec(tag: u16, bytes: &[u8]) -> (u16, Vec<u8>) {
    (tag, bytes.to_vec())
}

#[test]
fn a_tag_is_never_the_end_tag_and_depends_on_name_and_type() {
    let a = sav::tag("best", "u8");
    assert_ne!(a, sav::END);
    assert_ne!(
        a,
        sav::tag("best", "u16"),
        "a type change gives another tag"
    );
    assert_ne!(a, sav::tag("worst", "u8"));
    assert_eq!(a, sav::tag("best", "u8"), "a tag is a pure function");
}

#[test]
fn the_stride_is_the_records_and_the_end_tag_and_slots_fill_the_first_bank() {
    let l = layout(&[1, 2]);
    assert_eq!(l.stride, (4 + 1) + (4 + 2) + 2);
    // Each slot takes its stride and its checksum's two header bytes.
    assert_eq!(
        u32::from(l.slots),
        ((SRAM - u32::from(sav::HEADER_FIXED)) / (u32::from(l.stride) + 2)).min(255)
    );
    assert_eq!(l.header_len(), sav::HEADER_FIXED + 2 * u16::from(l.slots));
    assert_eq!(l.slot_at(0), Some(l.header_len()));
    assert_eq!(l.slot_at(1), Some(l.header_len() + l.stride));
    assert_eq!(l.slot_at(l.slots), None);
}

#[test]
fn a_32k_save_ram_lays_slots_over_every_bank() {
    // `save_slots: 4` divides the whole 32 KiB: (32768 − 16) / 4.
    let fixed = Layout::of(32768, Some(4), &[2354]).expect("a 16-pattern slot");
    assert_eq!(fixed.stride, 8188);
    assert_eq!(fixed.slot_at(0), Some(16));
    assert_eq!(fixed.slot_at(3), Some(16 + 3 * 8188));
    assert_eq!(u32::from(fixed.slot_at(3).unwrap()) + 8188, 32768);
    assert!(
        u32::from(fixed.slot_at(1).unwrap()) >= sav::BANK,
        "slot 1 begins in the second bank"
    );
    // The derived layout counts over the whole RAM too.
    let a = Layout::new(32768, &[100]).unwrap();
    let b = Layout::new(8192, &[100]).unwrap();
    assert_ne!(a, b, "a 32 KiB battery is not laid out in 8 KiB");
    assert_eq!(
        u32::from(a.slots),
        ((32768 - u32::from(sav::HEADER_FIXED)) / (u32::from(a.stride) + 2)).min(255)
    );
}

#[test]
fn a_record_past_a_bank_has_a_layout_while_it_fits_the_ram() {
    assert!(
        Layout::new(32768, &[8192]).is_some(),
        "a record may pass a bank"
    );
    // 4 + 32,754 + 2 is past the 32,760 bytes the header leaves.
    assert_eq!(Layout::new(32768, &[32754]), None);
    assert_eq!(Layout::new(SRAM, &[8192]), None, "and 8 KiB has no bank 1");
}

#[test]
fn a_save_writes_the_header_the_records_and_the_slot_checksum() {
    let l = layout(&[1, 2]);
    let mut img = Image::blank(SRAM);
    let records = [rec(0x1234, &[7]), rec(0xBEEF, &[1, 2])];
    assert!(img.save(l, 1, &records));
    let b = img.bytes();
    assert_eq!(b.len(), SRAM as usize);
    assert_eq!(&b[0..4], &sav::MAGIC);
    assert_eq!(b[4], sav::EDITION);
    assert_eq!(b[5], l.slots);
    assert_eq!(u16::from_le_bytes([b[6], b[7]]), l.stride);
    let at = usize::from(l.slot_at(1).unwrap());
    let region = &b[at..at + usize::from(l.stride)];
    assert_eq!(
        region,
        &[0x34, 0x12, 1, 0, 7, 0xEF, 0xBE, 2, 0, 1, 2, 0, 0],
        "tag, length and value, little-endian, then tag 0"
    );
    let sum = u16::from_le_bytes([b[8 + 2], b[8 + 2 + 1]]);
    assert_eq!(sum, sav::checksum(region));
    assert_ne!(sum, 0, "0 marks a slot with no save");
    // The first save writes every other slot's checksum 0: no save.
    assert_eq!(u16::from_le_bytes([b[8], b[9]]), 0);
}

#[test]
fn has_save_and_restore_read_back_a_good_slot_and_refuse_others() {
    let l = layout(&[1]);
    let mut img = Image::blank(SRAM);
    assert!(!img.has_save(0), "blank save RAM holds no save");
    assert_eq!(img.restore(0), None);
    assert!(img.save(l, 0, &[rec(9, &[42])]));
    assert!(img.has_save(0));
    assert!(!img.has_save(1));
    assert_eq!(img.restore(0), Some(vec![rec(9, &[42])]));
    assert_eq!(img.restore(1), None);
}

#[test]
fn a_bad_checksum_holds_no_save() {
    let l = layout(&[1]);
    let mut img = Image::blank(SRAM);
    img.save(l, 0, &[rec(9, &[42])]);
    let mut bytes = img.bytes().to_vec();
    let at = usize::from(l.slot_at(0).unwrap()) + 4;
    bytes[at] ^= 1;
    let img = Image::from_bytes(bytes);
    assert!(!img.has_save(0));
    assert_eq!(img.restore(0), None);
}

#[test]
fn a_slot_past_the_count_is_never_saved() {
    let l = layout(&[4000]);
    assert_eq!(l.slots, 2);
    let mut img = Image::blank(SRAM);
    assert!(!img.save(l, 2, &[rec(9, &[0; 4000])]));
    assert_eq!(img.bytes(), Image::blank(SRAM).bytes(), "nothing written");
    assert!(!img.has_save(2));
}

#[test]
fn a_save_under_another_layout_starts_the_header_over_and_drops_old_slots() {
    let old = layout(&[1]);
    let mut img = Image::blank(SRAM);
    img.save(old, 0, &[rec(9, &[1])]);
    img.save(old, 1, &[rec(9, &[2])]);
    // A rebuild adds a saved var: slot 0 still restores by the header's own
    // layout, its unknown tag skipped by the reader.
    assert_eq!(img.restore(1), Some(vec![rec(9, &[2])]));
    let new = layout(&[1, 2]);
    img.save(new, 0, &[rec(9, &[3]), rec(10, &[4, 5])]);
    assert_eq!(img.bytes()[5], new.slots);
    assert!(img.has_save(0));
    assert!(!img.has_save(1), "the old layout's slot 1 is gone");
}

#[test]
fn an_image_round_trips_through_its_bytes() {
    let l = layout(&[2]);
    let mut img = Image::blank(SRAM);
    img.save(l, 3, &[rec(77, &[1, 2])]);
    let again = Image::from_bytes(img.bytes().to_vec());
    assert_eq!(again.restore(3), Some(vec![rec(77, &[1, 2])]));
}

#[test]
fn a_record_running_past_its_slot_holds_no_save() {
    // A foreign writer's slot whose checksum holds but whose record claims
    // more bytes than the slot has. The reader once stopped before it and
    // restored the records ahead; since the checksum covers the records
    // through the end tag, found by walking them (save_slots, rulings ▸
    // Hundred-ninth round 1), a slot whose records reach no end tag
    // within its stride holds no save.
    let l = layout(&[1, 1]);
    let mut img = Image::blank(SRAM);
    img.save(l, 0, &[rec(9, &[1]), rec(10, &[2])]);
    let mut bytes = img.bytes().to_vec();
    let at = usize::from(l.slot_at(0).unwrap());
    bytes[at + 5 + 2] = 200; // the second record's length
    let region = bytes[at..at + usize::from(l.stride)].to_vec();
    let sum = sav::checksum(&region).to_le_bytes();
    bytes[8] = sum[0];
    bytes[9] = sum[1];
    let img = Image::from_bytes(bytes);
    assert_eq!(img.restore(0), None);
    assert!(!img.has_save(0));
}

#[test]
fn a_header_whose_slot_runs_past_the_bank_holds_no_save_there() {
    let mut bytes = vec![0u8; SRAM as usize];
    bytes[..4].copy_from_slice(&sav::MAGIC);
    bytes[4] = sav::EDITION;
    bytes[5] = 255;
    bytes[6] = 0xFF;
    bytes[7] = 0xFF;
    let img = Image::from_bytes(bytes);
    assert!(!img.has_save(0));
    assert!(!img.has_save(200));
    assert_eq!(img.restore(3), None);
}

/// Question 996 (a), ruled: a saved text's record is a count and up to
/// 128 scalars, two bytes each, so a text's record value is
/// [`sav::TEXT_RECORD`] bytes and its type form spells the capacity.
#[test]
fn a_texts_record_is_a_count_and_128_two_byte_scalars() {
    assert_eq!(sav::TEXT_CAP, 128);
    assert_eq!(sav::TEXT_RECORD, 1 + 2 * 128);
    // A slot holding one text: its record and the end tag.
    let l = layout(&[sav::TEXT_RECORD]);
    assert_eq!(l.stride, 4 + sav::TEXT_RECORD + 2);
}

/// A glyph's two bytes in a saved text's record (question 996 (a)): a
/// char of the BMP its own code point; a char past U+FFFF and a named
/// glyph a Private Use code, a pure function of the glyph so both
/// executors spell it alike without sharing a table — the applied call
/// the ruling's "refused when saved, or given a Private Use code" left
/// open, taken as the code because a run-time refusal would break the
/// saves the format exists for. In another build such a code restores as
/// a blank, as any glyph the build lacks does.
#[test]
fn a_glyphs_two_bytes_are_its_code_point_or_a_private_use_code() {
    let code = |c: char| sav::glyph_code(&Glyph::Char(c));
    assert_eq!(code('A'), 0x41);
    assert_eq!(code('♥'), 0x2665);
    // A Private Use char keeps its own code, and a char past the BMP
    // takes one by the formula: 0xE000 + (c − 0x10000) mod 6400.
    assert_eq!(code('\u{E000}'), 0xE000);
    assert_eq!(code('\u{10000}'), 0xE000);
    assert_eq!(code('\u{10001}'), 0xE001);
    // Two scalars 6400 apart take one code: the build refuses such a
    // pair (ldh-lower saves.rs), so no table holds both.
    assert_eq!(code('\u{11900}'), 0xE000);
    // A named glyph's code is a stable function of its name alone.
    let named = |n: &str| sav::glyph_code(&Glyph::Named(n.to_owned()));
    assert_eq!(named("heart"), named("heart"));
    assert_ne!(named("heart"), named("bullet"));
    // The blank the interpreter restores a missing glyph as has a code of
    // its own, not 0 (review rv226 F7): 0 is no glyph's code, so an old
    // record's 0 still reads as the blank; NUL is the blank and is never
    // numbered, so the glyph with this code cannot be drawn.
    assert_eq!(code('\u{0}'), 0xFFFF, "the blank's own code");
    assert_eq!(code('\u{FFFF}'), code('\u{0}'), "a glyph it collides with");
    // The glyphs of a plain text save as their code points in order.
    let text = Glyphs::plain("AB");
    let bytes: Vec<u8> = text
        .0
        .iter()
        .flat_map(|g| sav::glyph_code(g).to_le_bytes())
        .collect();
    assert_eq!(bytes, vec![0x41, 0x00, 0x42, 0x00]);
}

/// A code maps back to the glyph it spells through a host's list
/// ([`sav::glyph_of_code`]), a named glyph as itself — the restore's half
/// of [`sav::glyph_code`], which no build numbers one of but the
/// interpreter's own saves hold (leaf `gkIazN`). A code the list lacks is
/// None, which a restore reads as the blank.
#[test]
fn a_code_maps_back_to_the_glyph_it_spells() {
    let heart = Glyph::Named("heart".to_owned());
    let list = [Glyph::Char('A'), heart.clone(), Glyph::Char('\u{10001}')];
    assert_eq!(
        sav::glyph_of_code(sav::glyph_code(&Glyph::Char('A')), &list),
        Some(&Glyph::Char('A'))
    );
    assert_eq!(
        sav::glyph_of_code(sav::glyph_code(&heart), &list),
        Some(&heart)
    );
    assert_eq!(
        sav::glyph_of_code(sav::glyph_code(&Glyph::Char('\u{10001}')), &list),
        Some(&Glyph::Char('\u{10001}'))
    );
    assert_eq!(
        sav::glyph_of_code(sav::glyph_code(&Glyph::Char('Q')), &list),
        None,
        "a code the list lacks"
    );
    // The blank's own code is no glyph's in this list: NUL is never
    // numbered (the build refuses U+FFFF where it saves text), so a restore
    // reads it as the blank.
    assert_eq!(sav::glyph_of_code(sav::BLANK_CODE, &list), None);
}
