//! The `Target` enum and each target's profile (screen, RAM regions, OAM
//! limits, banks, B and E, palettes, frame rate): the one source for check,
//! budget and the interpreter (06 ▸ The target seam).
//!
//! A second target is a new `Target` variant and its profile here; no other
//! crate reads a machine figure from a literal.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

use std::fmt;
use std::str::FromStr;

mod clear;
mod dmg;
mod queue;
mod ring;
pub mod sound;
pub mod stream;

pub use clear::FixedLayer;
pub use queue::{Entry, Write};
pub use ring::{Fit, QueueRing, Record};

/// A machine a program builds for, keyed by target and region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// The original Game Boy (DMG), edition 1's one target.
    Dmg,
}

/// A name that is no target's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownTarget(pub String);

impl Target {
    /// Every target, in declaration order.
    pub const ALL: [Target; 1] = [Target::Dmg];

    /// The name `game { target: … }` and the CLI use.
    pub const fn name(self) -> &'static str {
        match self {
            Target::Dmg => "dmg",
        }
    }

    pub fn profile(self) -> &'static Profile {
        match self {
            Target::Dmg => &dmg::PROFILE,
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Target {
    type Err = UnknownTarget;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Target::ALL
            .into_iter()
            .find(|t| t.name() == s)
            .ok_or_else(|| UnknownTarget(s.to_owned()))
    }
}

/// One target's machine facts. The write budget's figures are semantics,
/// not tuning: they decide when a `double` flip shows and what `pending`
/// reads, so changing one is an edition-level change (04 ▸ 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub target: Target,
    pub screen: Screen,
    /// The background tile maps the hardware holds.
    pub maps: Maps,
    pub vram: Vram,
    pub oam: Oam,
    pub wram: Region,
    pub hram: Region,
    /// The RAM page a record keeps to, so a field's bytes are reached by
    /// stepping the address's low byte: no multi-byte value, owner record
    /// or slot crosses one (06 ▸ Memory layout).
    pub ram_page: u16,
    /// The bytes the call stack takes at the top of WRAM (06 ▸ Memory
    /// layout, the stack row).
    pub stack_bytes: u16,
    pub rom: Rom,
    /// The cartridge layouts a program may build for, the default first
    /// (06 ▸ Banking; rulings ▸ Eighty-fifth round 1).
    pub rom_layouts: &'static [RomLayout],
    /// The save memory sizes a cartridge offers, in bytes: what `game {
    /// sram: N }` may name (rulings ▸ Forty-second round 2).
    pub sram_sizes: &'static [u32],
    pub palettes: Palettes,
    pub write_budget: WriteBudget,
    pub frame_rate: FrameRate,
    /// The sound voices, in the order `std.sound`'s `Voice` declares them
    /// (04 §7a); a scene's `voices` names these.
    pub voices: &'static [Voice],
}

impl Profile {
    /// The voice named `name`, if the target has one.
    pub fn voice(&self, name: &str) -> Option<&'static Voice> {
        self.voices.iter().find(|v| v.name == name)
    }
}

/// One sound voice: the name `voices` takes, and the semitones it can sound
/// as `(lowest, highest)` above C1, which is `std.sound`'s pitch 0; None for
/// a voice with no pitch (noise).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub name: &'static str,
    pub pitches: Option<(u8, u8)>,
}

/// The visible screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub width_tiles: u16,
    pub height_tiles: u16,
    /// A tile's side in pixels.
    pub tile_px: u16,
}

impl Screen {
    pub const fn width_px(self) -> u16 {
        self.width_tiles * self.tile_px
    }

    pub const fn height_px(self) -> u16 {
        self.height_tiles * self.tile_px
    }
}

/// The hardware's background maps: a `double` map uses two, and a map plus
/// the window's rows must fit one's height (D-DOUBLE-WINDOW-ROWS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Maps {
    pub width_tiles: u16,
    pub height_tiles: u16,
    pub count: u8,
    /// The first map's address; each further map follows the one before.
    pub base: u16,
}

/// Video RAM's tile slots (06 ▸ Budgets, `ldh budget`'s VRAM line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vram {
    /// Tile slots in all, background, window and sprites together.
    pub tiles: u16,
    /// Tiles one background map can index: the background's own ids.
    pub tiles_per_map: u16,
    /// The objects' own tiles: the ids no background tile shares.
    pub object_tiles: u16,
    /// The ids an object's tile byte names; the ones from `object_tiles`
    /// up read the background's tile data.
    pub object_ids: u16,
    /// The bytes of one tile's data.
    pub tile_bytes: u16,
    /// Where slot 0's data lies; the slots follow one another.
    pub base: u16,
}

impl Vram {
    /// The address of tile slot `slot`'s data; None for a slot the
    /// hardware does not have.
    pub fn tile_address(&self, slot: u16) -> Option<u16> {
        (slot < self.tiles).then(|| self.base + slot * self.tile_bytes)
    }
}

/// Object attribute memory: how many sprites exist and show on one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oam {
    pub sprites: u8,
    pub per_line: u8,
    /// An object's width in pixels; its height is the sheet's object size.
    pub object_width: u8,
    /// Which of two overlapping objects draws on top.
    pub priority: ObjectPriority,
}

/// Which of two objects that overlap on a line draws on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectPriority {
    /// The one with the smaller X, and at the same X the earlier in the
    /// table (the DMG's rule).
    LeftmostThenTable,
    /// The earlier in the table, wherever it is.
    Table,
}

/// A RAM region: `len` bytes from `start`, at least one, ending at or
/// below $FFFF. The fields are private so that every region is one
/// [`Region::new`] accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    start: u16,
    len: u16,
}

impl Region {
    /// None for an empty region or one that runs past $FFFF.
    pub const fn new(start: u16, len: u16) -> Option<Region> {
        if len == 0 || start as u32 + len as u32 > 0x1_0000 {
            None
        } else {
            Some(Region { start, len })
        }
    }

    /// `Region::new` for a profile's constant: a bad region fails the build.
    pub(crate) const fn fixed(start: u16, len: u16) -> Region {
        match Region::new(start, len) {
            Some(r) => r,
            None => panic!("a profile's region is nonempty and ends by $FFFF"),
        }
    }

    pub const fn start(self) -> u16 {
        self.start
    }

    // A region is never empty, so there is no `is_empty`.
    #[allow(clippy::len_without_is_empty)]
    pub const fn len(self) -> u16 {
        self.len
    }

    /// The last address in the region.
    pub const fn end(self) -> u16 {
        // `new` keeps start + len - 1 within u16.
        self.start + (self.len - 1)
    }
}

/// A cartridge layout (06 ▸ Banking; rulings ▸ Eighty-fourth round 6,
/// Eighty-fifth round 1): MBC5, the default, or a plain 32 KB ROM with no
/// mapper and no save RAM, which `game { rom: 32k }` asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RomLayout {
    /// MBC5, what a manifest with no `rom:` builds for.
    #[default]
    Mbc5,
    /// `rom: 32k`: banks 0 and 1, always mapped, and no RAM.
    Plain32k,
}

impl RomLayout {
    /// How `rom:` spells it; the default has no spelling.
    pub const fn spelling(self) -> Option<&'static str> {
        match self {
            RomLayout::Mbc5 => None,
            RomLayout::Plain32k => Some("32k"),
        }
    }

    /// The layout `rom:` names by `s`, if any.
    pub fn from_spelling(s: &str) -> Option<Self> {
        [RomLayout::Mbc5, RomLayout::Plain32k]
            .into_iter()
            .find(|l| l.spelling() == Some(s))
    }

    /// Whether a mapper switches banks.
    pub const fn has_mapper(self) -> bool {
        matches!(self, RomLayout::Mbc5)
    }

    /// Whether the cartridge can carry save RAM (`sram:`).
    pub const fn has_save_ram(self) -> bool {
        matches!(self, RomLayout::Mbc5)
    }

    /// The most ROM the layout holds, where it is fixed by the layout and
    /// not by the mapper ([`Rom::max_bytes`]).
    pub const fn max_bytes(self) -> Option<u32> {
        match self {
            RomLayout::Mbc5 => None,
            RomLayout::Plain32k => Some(32 * 1024),
        }
    }
}

/// ROM banking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rom {
    pub bank_bytes: u32,
    /// The most ROM the mapper addresses.
    pub max_bytes: u32,
}

impl Rom {
    pub const fn banks(self) -> u32 {
        self.max_bytes / self.bank_bytes
    }
}

/// How many palettes of each kind, and shades in each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palettes {
    pub background: u8,
    pub object: u8,
    pub shades: u8,
}

/// The write queue's drain costs, in byte-equivalents (04 ▸ 7). The
/// shaping function both executors call (06 ▸ The target seam) is beside
/// them (queue.rs: [`WriteBudget::shape`] and [`WriteBudget::group`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteBudget {
    /// B: what one drain may spend.
    pub budget: u32,
    /// E: each entry's charge beyond its length.
    pub entry: u32,
    /// The most tileset tiles a tick's seamless stream queues (04 §7 ▸
    /// Tile data under `seamless` ▸ The order). The share the drain
    /// leaves may hold more, but a streamed tile costs about 550 M-cycles
    /// in the tick that queues it, so a note-start tick, which has about
    /// 2,800 T of idle, has room for four.
    pub stream_limit: u32,
    /// A parted sprite's unit's charge: its 32 bytes copied from the
    /// store, its record's check, and its handler's own work, which is
    /// more than a copy entry's (04 §7 ▸ Sprite parts). Measured on a
    /// banked drain, 349 M-cycles a unit, which is 78 charged bytes at
    /// the drain's 4.5 M-cycles a byte (323 M unbanked).
    pub part_charge: u32,
    /// The most part units a tick's stream queues, beside
    /// [`WriteBudget::stream_limit`] (04 §7 ▸ Sprite parts). A unit's
    /// lookup and append cost about 830 M-cycles in the tick that queues
    /// it, on top of the scan that finds it (1,000 to 2,800), more than a
    /// tick the app has not filled has to spare; a note-start tick queues
    /// none (the gate).
    pub parts_limit: u32,
    /// H: a lane's group header, once in a tick that lane has an entry.
    pub group_header: u32,
    /// F: a `double` map's flip.
    pub flip: u32,
    /// L: the switch to the `double` lane in a drain where both drain.
    pub lane_switch: u32,
    /// An entry splits where it would cross a page of this size.
    pub page_bytes: u32,
    /// The ring the visible lane is kept in, which decides when an append
    /// blocks (ring.rs).
    pub ring: QueueRing,
}

/// The frame rate as an exact ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameRate {
    pub clock_hz: u32,
    pub cycles_per_frame: u32,
}

impl FrameRate {
    /// Frames per thousand seconds, truncated.
    pub const fn millihertz(self) -> u32 {
        (self.clock_hz as u64 * 1000 / self.cycles_per_frame as u64) as u32
    }
}
