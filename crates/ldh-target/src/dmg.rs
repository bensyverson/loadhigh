//! The `dmg` profile: the original Game Boy. Hardware figures are Pan
//! Docs' as 04 ▸ 7 and 06 cite them; the write budget's are S3's
//! measurements (04 ▸ 7, rulings ▸ Fourteenth round 2).

use crate::{FrameRate, Maps, Oam, Palettes, Profile, Region, Rom, Screen, Target, WriteBudget};

pub(crate) const PROFILE: Profile = Profile {
    target: Target::Dmg,
    screen: Screen {
        width_tiles: 20,
        height_tiles: 18,
        tile_px: 8,
    },
    maps: Maps {
        width_tiles: 32,
        height_tiles: 32,
        count: 2,
    },
    oam: Oam {
        sprites: 40,
        per_line: 10,
    },
    wram: Region {
        start: 0xC000,
        len: 8 * 1024,
    },
    hram: Region {
        start: 0xFF80,
        len: 127,
    },
    // MBC5, ruled (06 ▸ Banking).
    rom: Rom {
        bank_bytes: 16 * 1024,
        max_bytes: 8 * 1024 * 1024,
    },
    // BGP, OBP0 and OBP1.
    palettes: Palettes {
        background: 1,
        object: 2,
        shades: 4,
    },
    write_budget: WriteBudget {
        budget: 170,
        entry: 5,
        group_header: 8,
        flip: 12,
        lane_switch: 14,
        page_bytes: 256,
    },
    // 4,194,304 Hz over 154 lines of 456 dots: 59.73 Hz.
    frame_rate: FrameRate {
        clock_hz: 4_194_304,
        cycles_per_frame: 70_224,
    },
};
