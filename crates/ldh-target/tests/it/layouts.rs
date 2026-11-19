//! The cartridge layouts a target builds for (06 ▸ Banking; rulings ▸
//! Eighty-fourth round 6, Eighty-fifth round 1): MBC5, the default, and a
//! plain 32 KB ROM with no mapper and no save RAM, asked for by `rom: 32k`.

use ldh_target::{RomLayout, Target};

#[test]
fn dmg_offers_mbc5_first_then_32k() {
    assert_eq!(
        Target::Dmg.profile().rom_layouts,
        &[RomLayout::Mbc5, RomLayout::Plain32k]
    );
    assert_eq!(RomLayout::default(), RomLayout::Mbc5);
}

#[test]
fn only_32k_is_spelled() {
    assert_eq!(RomLayout::Mbc5.spelling(), None);
    assert_eq!(RomLayout::Plain32k.spelling(), Some("32k"));
    assert_eq!(RomLayout::from_spelling("32k"), Some(RomLayout::Plain32k));
    for other in ["mbc5", "64k", "32768", "32K", ""] {
        assert_eq!(RomLayout::from_spelling(other), None, "{other}");
    }
}

#[test]
fn the_32k_layout_has_no_mapper_no_save_ram_and_32_kib() {
    assert!(RomLayout::Mbc5.has_mapper());
    assert!(RomLayout::Mbc5.has_save_ram());
    assert!(!RomLayout::Plain32k.has_mapper());
    assert!(!RomLayout::Plain32k.has_save_ram());
    assert_eq!(RomLayout::Plain32k.max_bytes(), Some(32 * 1024));
    assert_eq!(RomLayout::Mbc5.max_bytes(), None);
}
