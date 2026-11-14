//! What an asset declaration holds that the program reads as it runs (09 ▸
//! How the language references assets): a sprite's animations, a
//! tileset's tile properties, and a map's cells and legend spawns. The
//! pixels and sounds are the asset pipeline's and are not here.

use super::ty::{AssetId, FieldIx, KindId, PoolId};

/// An asset's run-time data, by its kind.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum AssetData {
    /// Nothing the program reads beyond its names (a font, a sound, a
    /// palette), or a declaration whose data is another item's.
    #[default]
    None,
    /// A sprite's animations, by [`super::AnimIx`] (name order, as
    /// [`super::AssetDecl::anims`]).
    Sprite {
        anims: Vec<Animation>,
    },
    /// A tileset's properties, from its `tileprops` (09 ▸ Tile-kind
    /// properties): each property it sets, in written order.
    Tiles {
        props: Vec<TileProp>,
    },
    Map(MapData),
}

/// `run: [run1, run2] every 8`: frames by index into the sprite's
/// members, and the ticks each frame shows; None where `every` is not
/// written, a rate no part gives (question 435).
#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub frames: Vec<u16>,
    pub every: Option<u16>,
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
    /// index into the tileset's members; None where its legend entry names
    /// no tile kind (`'@': spawn Hero`), a cell no part gives a tile
    /// (question 434).
    pub rows: Vec<Vec<Option<u16>>>,
    /// The legend's spawns, in reading order (rows top to bottom, each
    /// left to right): the order the scene start makes them (04 §3 ▸
    /// Recycling pools: "legend spawns counting in legend order").
    pub spawns: Vec<LegendSpawn>,
}

/// Where a map's cells live (09 ▸ Map; 04 §7 ▸ Logic-readable maps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapStorage {
    /// In ROM only: `settile` on it is the checker's to refuse.
    Rom,
    /// `ram`: a shadow in WRAM, reloaded at every scene start.
    Ram,
    /// `edits N`: an edit log of N cells.
    Edits(u16),
    /// `double`: two hardware maps, flipped.
    Double,
}

/// `'w': empty spawn Walker in walkers` at one cell: the actor made there
/// at the scene's start, with its `pos` the cell's top-left pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegendSpawn {
    pub row: u16,
    pub col: u16,
    pub kind: KindId,
    /// The pool it is spawned into, or None for the kind's single slot.
    pub pool: Option<PoolId>,
}
