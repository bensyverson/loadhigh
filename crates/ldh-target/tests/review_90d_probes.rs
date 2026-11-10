//! Review probes for 90d3b5e (rev-90d). A probe named `defect_*` is red
//! today and shows a finding; one named `sound_*` is green and records an
//! edge that was checked and holds.

use ldh_target::{Region, Target};

/// `Region`'s fields were public, and `end()` computed `start + (len - 1)`
/// in u16: an empty region underflowed and one reaching past $FFFF
/// overflowed, each a panic in debug, from safe public API. The fields are
/// private now and `Region::new` refuses both, so `end()` cannot fail.
/// Rewritten by tab (leaf 0KaqlZ): the original built the struct literals
/// the fix forbids.
#[test]
fn defect_region_end_does_not_panic_at_the_edges() {
    assert_eq!(Region::new(0xC000, 0), None, "len 0");
    assert_eq!(Region::new(0xFF80, 0x81), None, "past $FFFF");
    let top = Region::new(0xFF80, 0x80).expect("reaches $FFFF exactly");
    assert!(std::panic::catch_unwind(|| top.end()).is_ok());
    assert_eq!(top.end(), 0xFFFF);
}

/// The DMG figures not covered by tests/dmg.rs, against Pan Docs.
#[test]
fn sound_dmg_derived_figures() {
    let p = Target::Dmg.profile();
    assert_eq!(p.rom.banks(), 512);
    assert_eq!(p.hram.end(), 0xFFFE, "HRAM stops below IE at $FFFF");
    assert_eq!(p.frame_rate.cycles_per_frame, 154 * 456);
    assert_eq!(p.screen.width_px() / p.screen.tile_px, p.screen.width_tiles);
}
