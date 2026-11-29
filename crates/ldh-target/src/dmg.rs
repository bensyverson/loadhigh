//! The `dmg` profile: the original Game Boy. Hardware figures are Pan
//! Docs' as 04 ▸ 7 and 06 cite them; the write budget's are S3's
//! measurements (04 ▸ 7, rulings ▸ Fourteenth round 2).

use crate::{
    FrameRate, Maps, Oam, ObjectPriority, Palettes, Profile, QueueRing, Region, Rom, RomLayout,
    Screen, Target, Voice, Vram, WriteBudget,
};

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
        // $9800 and $9C00 (Pan Docs ▸ Tile Maps).
        base: 0x9800,
    },
    // $8000-$97FF holds 384 tiles. LCDC bit 4 clear gives the background
    // 256 of them (ids 128 to 255 at $8800, 0 to 127 at $9000) and the
    // objects 128 of their own ($8000-$87FF), 384 in all (06 ▸ Memory
    // layout ▸ VRAM, Revision 1927).
    vram: Vram {
        tiles: 384,
        tiles_per_map: 256,
        object_tiles: 128,
        object_ids: 256,
        // 8 × 8 pixels of 2 bits (Pan Docs ▸ Tile Data).
        tile_bytes: 16,
        base: 0x8000,
    },
    oam: Oam {
        sprites: 40,
        per_line: 10,
        object_width: 8,
        // Pan Docs ▸ OAM ▸ Drawing priority (04 §7 ▸ Sprites).
        priority: ObjectPriority::LeftmostThenTable,
    },
    wram: Region::fixed(0xC000, 8 * 1024),
    hram: Region::fixed(0xFF80, 127),
    // `inc l` steps within a 256-byte page (patterns.md §1).
    ram_page: 256,
    stack_bytes: 256,
    // MBC5, ruled (06 ▸ Banking).
    rom: Rom {
        bank_bytes: 16 * 1024,
        max_bytes: 8 * 1024 * 1024,
    },
    // MBC5, or 32 KB with no mapper (rulings ▸ Eighty-fifth round 1).
    rom_layouts: &[RomLayout::Mbc5, RomLayout::Plain32k],
    // MBC5 save RAM: one 8 KiB bank, or four (05 ▸ Save/SRAM).
    sram_sizes: &[8 * 1024, 32 * 1024],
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
        stream_limit: 4,
        part_charge: 78,
        parts_limit: 1,
        flip: 12,
        lane_switch: 14,
        page_bytes: 256,
        // Spike S3's 1,024-byte queue and ldh-gb queue.asm's record layouts.
        // No larger: the ROM counts a frame's records in a byte, and 1,536
        // bytes would hold 256 of the streamer's 6-byte cells (question 549).
        ring: QueueRing {
            bytes: 1024,
            header: 4,
            entry: 8,
            column: 6,
            unit: 8,
            fill: 8,
            fill_max: 32,
            wrap: 2,
        },
    },
    // 4,194,304 Hz over 154 lines of 456 dots: 59.73 Hz.
    frame_rate: FrameRate {
        clock_hz: 4_194_304,
        cycles_per_frame: 70_224,
    },
    // A pulse voice's period reaches C2 to C8 and the wave voice, an
    // octave lower for the same period, C1 to C7 (05-kernel-sequencer.md
    // ▸ The sound service).
    voices: &[
        Voice {
            name: "pulse1",
            pitches: Some((12, 84)),
        },
        Voice {
            name: "pulse2",
            pitches: Some((12, 84)),
        },
        Voice {
            name: "wave",
            pitches: Some((0, 72)),
        },
        Voice {
            name: "noise",
            pitches: None,
        },
    ],
};
