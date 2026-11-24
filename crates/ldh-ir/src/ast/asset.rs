//! What an asset declaration holds that the program reads as it runs (09 ▸
//! How the language references assets): a sprite's animations, a
//! tileset's tile properties, and a map's cells and legend spawns; and
//! what the asset pipeline and `blit` read from the declaration (questions
//! 520 and 541): a sprite's size and target sheets, a picture's size, a
//! font's width and an `animtiles`' frame lists; and an inline `sfx`'s one
//! tone. The pixels and the sounds of files are the asset pipeline's and
//! are not here.

use super::call::SpawnArg;
use super::decl::Size;
use super::ty::{AssetId, FieldIx, KindId, PoolId};

/// An asset's run-time data, by its kind.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum AssetData {
    /// Nothing the program reads beyond its names (a sound, a palette),
    /// or a declaration whose data is another item's.
    #[default]
    None,
    /// A sprite's animations, by [`super::AnimIx`] (name order, as
    /// [`super::AssetDecl::anims`]); its declared frame size in pixels
    /// (`16x16`); and its target sheets, `dmg "file"`, in written order.
    Sprite {
        anims: Vec<Animation>,
        size: Size,
        sheets: Vec<TargetSheet>,
    },
    /// A picture's declared size in tiles (`picture p 160x144` is 20 by
    /// 18): `blit` writes one entry per tile row of its width (04 §7).
    Picture {
        tiles: Size,
    },
    /// A canvas's declared size in pixels (`canvas pad 128x96` is 128 by
    /// 96, 16 by 12 tiles) and whether it is `saved` (04 §7 ▸ Canvases).
    Canvas {
        size: Size,
        saved: bool,
    },
    /// A font's width, `fixed` or `variable`.
    Font {
        width: FontWidth,
    },
    /// An `animtiles` declaration (04 §7 ▸ Background tile animation).
    AnimTiles(AnimTiles),
    /// A tileset's properties, from its `tileprops` (09 ▸ Tile-kind
    /// properties): each property it sets, in written order.
    Tiles {
        props: Vec<TileProp>,
    },
    Map(MapData),
    /// An `sfx` declared inline as one tone (03 ▸ An `sfx` declared
    /// inline; 04 §7a ▸ An inline tone).
    Tone(Tone),
    /// A `palette`'s four colors, shade 0's first (09 ▸ Palettes): on the
    /// `dmg` target the host asks gbcli for its BGP byte (04 §7 ▸ The
    /// background's palette).
    Palette {
        colors: [PaletteColor; 4],
    },
    /// A `shade` item's one pin (question 993): the color as written (`#rgb`
    /// doubles each digit, as a palette color's does) and the shade, 0 to
    /// 3, its gray names. The pin reaches the host ahead of every
    /// automatic rule; until then it is carried and read by no run.
    ShadePin {
        color: [u8; 3],
        shade: u8,
    },
}

/// The four grays a palette may write and a `shade` item names, in shade
/// order: white 0 to black 3 (04 §7 ▸ The background's palette). One
/// definition, read here, by the checker's color rules (palette_colors.rs),
/// the typed AST's printer and `ldh build`'s shade listing; the grammar's
/// error sentence (ldh-syntax) spells the same four.
pub const GRAY_NAMES: [&str; 4] = ["white", "lightgray", "darkgray", "black"];

/// Whether `name` is a palette name (09 ▸ Names and paths gbcli refuses):
/// lowercase letters, digits and `_`, starting with a letter (gbcli's
/// `[a-z][a-z0-9_]*`, leaf `ZouqXa`), and never `dmg`, the name gbcli
/// keeps for the DMG's own grays.
///
/// One definition, read by D-PALETTE-NAME (ldh-check's palette_names.rs)
/// and by ldh-assets' plan, which sends no palette under a name gbcli
/// refuses, since one would stop the whole conversion (09 Revision 1254;
/// its colors go under a stand-in, Revision 1379).
pub fn is_palette_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name != "dmg"
        && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// One color of a `palette` (rulings ▸ Forty-sixth round 4, question 192).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteColor {
    /// `white`, `lightgray`, `darkgray` or `black`: the shade, 0 to 3,
    /// it is under every rule (04 §7 ▸ The background's palette).
    Gray(u8),
    /// A hex color as `#rrggbb` writes it (`#rgb` doubles each digit).
    Rgb([u8; 3]),
}

/// The grays as the assets pipeline sends them (09 ▸ Palettes): gbcli's
/// known gray palette, `#ffffff #aaaaaa #555555 #000000`, whose shades
/// its rules map to 0 to 3 when no art stretches them. One definition,
/// read by the checker (W-PALETTE-COLORS-MERGE) and ldh-assets's plan
/// (crates/ldh-assets/src/plan.rs ▸ `rgb555`).
const GRAY_RGB: [u8; 4] = [0xff, 0xaa, 0x55, 0x00];

impl PaletteColor {
    /// One palette color as written (09 ▸ Palettes): a gray's name, or
    /// `#rgb` or `#rrggbb`. None for any other name or digit count,
    /// which the checker refuses by another code.
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(shade) = GRAY_NAMES.iter().position(|g| *g == text) {
            return Some(Self::Gray(shade as u8));
        }
        let digits = text.strip_prefix('#')?;
        let hex = match digits.len() {
            3 => digits.chars().flat_map(|c| [c, c]).collect(),
            6 => digits.to_owned(),
            _ => return None,
        };
        let channel = |i: usize| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok();
        Some(Self::Rgb([channel(0)?, channel(1)?, channel(2)?]))
    }

    /// The color's channels as the assets pipeline sends it (09 ▸
    /// Palettes): a gray as [`GRAY_RGB`] gives it, a hex color as
    /// written.
    pub fn rgb888(&self) -> [u8; 3] {
        match *self {
            Self::Gray(s) => [GRAY_RGB[usize::from(s.min(3))]; 3],
            Self::Rgb(rgb) => rgb,
        }
    }

    /// The color's channels truncated to RGB555, which two spellings of
    /// one color share (08 ▸ W-PALETTE-COLORS-MERGE): each channel's
    /// top 5 bits.
    pub fn rgb555(&self) -> [u8; 3] {
        self.rgb888().map(|c| c >> 3)
    }
}

/// `tone E6 to A6 for 4`: the note it starts on and the note it glides
/// to, each in semitones above C1 (std.sound's `pitch(note)`; C2 to C8,
/// 12 to 84), the same note where no `to` is written; and its length in
/// ticks, 1 to 255.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub from: u8,
    pub to: u8,
    pub ticks: u8,
}

impl Tone {
    /// The pitch at step `k`, in std.sound's 256ths of a semitone above
    /// C1: the start note's plus (end − start) × k ÷ (N − 1), truncated
    /// toward the start, so the last sounding step is the end note. The
    /// interpreter plays it and the lowering tabulates it, so both read
    /// this one definition.
    pub fn pitch_at(self, k: u8) -> u16 {
        let from = i32::from(self.from) << 8;
        let span = (i32::from(self.to) - i32::from(self.from)) << 8;
        let steps = i32::from(self.ticks.max(2)) - 1;
        let p = from + span * i32::from(k) / steps;
        u16::try_from(p).unwrap_or(0)
    }
}

/// `dmg "art/hero.dmg.png"`: a sprite's sheet for one target, the file as
/// written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetSheet {
    pub target: String,
    pub path: String,
}

/// `font NAME fixed` or `font NAME variable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWidth {
    Fixed,
    Variable,
}

/// `animtiles cascade (lip, lip2) (body, body2) every 4`: the tileset whose
/// kinds the frames are, each frame list by index into its members (a
/// list's first frame its base, the tile in video memory the steps
/// rewrite), and the ticks each frame shows. Where the steps' tiles sit in
/// video memory is the compiler's tile placement, not here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimTiles {
    pub tileset: AssetId,
    pub lists: Vec<Vec<u16>>,
    pub every: u16,
}

/// `run: [run1, run2] every 8`: frames by index into the sprite's
/// members, and the ticks each frame shows (an animation with no `every`
/// is refused, D-ANIM-NO-EVERY, rulings ▸ Eighty-second round 6; one
/// whose cycle, `every` × frames, passes 65,535 ticks is D-COUNT-RANGE).
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub frames: Vec<u16>,
    pub every: u16,
}

/// `solid: [wall, floor]`: a property of
/// [`super::Program::tile_props`] and the tile kinds that have it, by index
/// into the tileset's members.
#[derive(Clone, Debug, PartialEq)]
pub struct TileProp {
    pub prop: FieldIx,
    pub kinds: Vec<u16>,
}

/// A map's text literal read through its legend (09 ▸ Map: a legend and
/// `{c*n}` runs), and its options.
#[derive(Clone, Debug, PartialEq)]
pub struct MapData {
    /// Its tileset: the one its `tiles NAME` option names, or else the one
    /// that declares every kind of its legend (03 ▸ Asset handles).
    pub tileset: AssetId,
    /// `cell 8` or `cell 16`: pixels per cell side.
    pub cell: u8,
    pub storage: MapStorage,
    /// Rows top to bottom, each the same width: a cell's tile kind, by
    /// index into the tileset's members. None in no checked program: a
    /// spawn or point entry with no kind is D-LEGEND-NO-TILE (question
    /// 434; rulings ▸ Eighty-second round 5, Eighty-third round 1).
    pub rows: Vec<Vec<Option<u16>>>,
    /// The legend's spawns, in reading order (rows top to bottom, each
    /// left to right): the order the scene start makes them (04 §3 ▸
    /// Recycling pools: "legend spawns counting in legend order").
    pub spawns: Vec<LegendSpawn>,
    /// Its `bank NAME` option: the maps naming one bank share a ROM bank
    /// in a banked game (06 ▸ Banking; question 753 (a)).
    pub bank: Option<String>,
}

/// Where a map's cells live (09 ▸ Map; 04 §7 ▸ Logic-readable maps): what
/// logic reads them through, and whether the picture is double-buffered,
/// two independent options (`ram double`, fixtures/parse/s4/blocks.ldh).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapStorage {
    pub cells: MapCells,
    /// `double`: two hardware maps, flipped (04 §7 ▸ A back buffer).
    pub double: bool,
}

/// What logic reads a map's cells through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapCells {
    /// The ROM map only: `settile` on it is the checker's to refuse.
    Rom,
    /// `ram`: a shadow in WRAM, reloaded at every scene start.
    Ram,
    /// `edits N`: the ROM map and an edit log of N cells.
    Edits(u16),
}

/// `'w': empty spawn Walker in walkers` at one cell: the actor made there
/// at the scene's start, with its `pos` the cell's top-left pixel and,
/// where its kind has a `cell` field, `cell` the cell's coordinates; then
/// the entry's arguments, which override both (05 ▸ Spawn points in maps).
#[derive(Clone, Debug, PartialEq)]
pub struct LegendSpawn {
    pub row: u16,
    pub col: u16,
    pub kind: KindId,
    /// The pool it is spawned into, or None for the kind's single slot.
    pub pool: Option<PoolId>,
    /// `spawn Walker(pos: (4, 0))`'s arguments in written order, each
    /// `Exactly` its field's type, as a spawn statement's are; every cell
    /// of the entry's character carries the same.
    pub args: Vec<SpawnArg>,
}
