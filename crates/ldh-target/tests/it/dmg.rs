//! The `dmg` profile carries every figure 04 ▸ 7 and 06 ▸ The target seam
//! name, at their values. A field removed from the profile fails to compile
//! here; a figure changed fails at run time (a changed B, E, H, F or L is an
//! edition-level semantics change, 04 ▸ 7).

use ldh_target::{Profile, Target};

fn dmg() -> &'static Profile {
    Target::Dmg.profile()
}

#[test]
fn the_screen_is_20_by_18_tiles_of_8_pixels() {
    let s = dmg().screen;
    assert_eq!((s.width_tiles, s.height_tiles, s.tile_px), (20, 18, 8));
    assert_eq!((s.width_px(), s.height_px()), (160, 144));
}

#[test]
fn oam_holds_40_sprites_and_10_per_line() {
    let o = dmg().oam;
    assert_eq!((o.sprites, o.per_line), (40, 10));
}

#[test]
fn an_object_is_8_wide_and_the_leftmost_draws_on_top() {
    let o = dmg().oam;
    assert_eq!(o.object_width, 8);
    // Pan Docs ▸ OAM ▸ Drawing priority: on the DMG the smaller X wins,
    // and the earlier in the table at the same X (04 §7 ▸ Sprites).
    assert_eq!(o.priority, ldh_target::ObjectPriority::LeftmostThenTable);
}

#[test]
fn the_write_budget_is_b_170_e_5_h_8_f_12_l_14() {
    let w = dmg().write_budget;
    assert_eq!(w.budget, 170, "B");
    assert_eq!(w.entry, 5, "E");
    assert_eq!(w.group_header, 8, "H");
    assert_eq!(w.flip, 12, "F");
    assert_eq!(w.lane_switch, 14, "L");
    assert_eq!(w.page_bytes, 256, "an entry splits at a 256-byte page");
}

#[test]
fn ram_is_8_kib_of_wram_and_127_bytes_of_hram() {
    let p = dmg();
    assert_eq!(
        (p.wram.start(), p.wram.len(), p.wram.end()),
        (0xC000, 8192, 0xDFFF)
    );
    assert_eq!(
        (p.hram.start(), p.hram.len(), p.hram.end()),
        (0xFF80, 127, 0xFFFE)
    );
}

/// 06 ▸ Budgets: "VRAM tiles used/256 per map and /384 total with sprites".
#[test]
fn vram_holds_384_tiles_and_a_map_reaches_256() {
    let v = dmg().vram;
    assert_eq!((v.tiles, v.tiles_per_map), (384, 256));
}

#[test]
fn rom_banks_are_16_kib_up_to_mbc5s_8_mib() {
    let r = dmg().rom;
    assert_eq!(r.bank_bytes, 16 * 1024);
    assert_eq!(r.max_bytes, 8 * 1024 * 1024);
    assert_eq!(r.banks(), 512);
}

#[test]
fn two_32_by_32_background_maps() {
    let m = dmg().maps;
    assert_eq!((m.width_tiles, m.height_tiles, m.count), (32, 32, 2));
}

#[test]
fn one_background_and_two_object_palettes_of_four_shades() {
    let p = dmg().palettes;
    assert_eq!((p.background, p.object, p.shades), (1, 2, 4));
}

#[test]
fn the_frame_rate_is_59_73_hz() {
    let f = dmg().frame_rate;
    assert_eq!((f.clock_hz, f.cycles_per_frame), (4_194_304, 70_224));
    assert_eq!(f.millihertz(), 59_727);
}

#[test]
fn targets_are_named_and_parsed() {
    assert_eq!(Target::Dmg.name(), "dmg");
    assert_eq!("dmg".parse(), Ok(Target::Dmg));
    assert!("nes".parse::<Target>().is_err());
    assert_eq!(Target::ALL, [Target::Dmg]);
    assert_eq!(dmg().target, Target::Dmg);
}

#[test]
fn the_four_voices_are_named_with_their_pitch_ranges() {
    // Semitones above C1 (04 §7a): a pulse voice reaches C2 to C8, the
    // wave voice C1 to C7; noise has no pitch.
    let voices: Vec<_> = dmg().voices.iter().map(|v| (v.name, v.pitches)).collect();
    assert_eq!(
        voices,
        [
            ("pulse1", Some((12, 84))),
            ("pulse2", Some((12, 84))),
            ("wave", Some((0, 72))),
            ("noise", None),
        ]
    );
    assert_eq!(dmg().voice("wave").map(|v| v.name), Some("wave"));
    assert!(dmg().voice("pulse3").is_none());
}
