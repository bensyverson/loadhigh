//! Where a tile id's data lies in video memory on the DMG (06 ▸ Memory
//! layout ▸ VRAM, Revision 1927). The ROM runs LCDC bit 4 clear: the
//! background and window read their ids from `$8800` (ids 128 to 255 at
//! `$8800-$8FFF`) and `$9000` (ids 0 to 127 at `$9000-$97FF`), while an
//! object always reads `$8000`-based (ids 0 to 255 at `$8000-$8FFF`). So
//! objects 0 to 127 own `$8000-$87FF`, the background's 256 ids lie past
//! them, and the 384 tiles of video memory hold 128 object tiles beside
//! 256 background tiles. An object id of 128 or more reads the data of the
//! background's id of the same number: a program may use one only where
//! the background does not.

/// The bytes of one tile.
pub const TILE_BYTES: u16 = 16;

/// The first byte of tile data, where object id 0 lies.
pub const TILE_DATA: u16 = 0x8000;

/// The bytes of tile data, `$8000-$97FF`.
pub const TILE_DATA_BYTES: u32 = 0x1800;

/// The ids a background map byte names.
pub const BACKGROUND_TILES: u16 = 256;

/// The object ids that need no thought: below the ids the background's
/// `$8800` half takes.
pub const OBJECT_TILES: u16 = 128;

/// The background id from which `$8800` addressing begins; the ids below
/// lie at `$9000`.
const HIGH_FROM: u16 = 128;
const LOW_BASE: u16 = 0x9000;
const HIGH_BASE: u16 = 0x8800;

/// The address of background tile `id`'s data.
pub fn background_address(id: u8) -> u16 {
    let id = u16::from(id);
    if id < HIGH_FROM {
        LOW_BASE + id * TILE_BYTES
    } else {
        HIGH_BASE + (id - HIGH_FROM) * TILE_BYTES
    }
}

/// The address of object tile `id`'s data.
pub fn object_address(id: u8) -> u16 {
    TILE_DATA + u16::from(id) * TILE_BYTES
}

/// Where `tiles` consecutive background ids from `first` lie, as runs of
/// consecutive addresses: `(address, first tile of the run, tiles)`. The
/// ids 127 and 128 are not neighbors in memory, so a range that crosses
/// them is two runs.
pub fn background_runs(first: u16, tiles: usize) -> Vec<(u16, usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < tiles {
        let id = usize::from(first) + at;
        let room = if id < usize::from(HIGH_FROM) {
            usize::from(HIGH_FROM) - id
        } else {
            tiles
        };
        let n = room.min(tiles - at);
        out.push((background_address(id as u8), at, n));
        at += n;
    }
    out
}
