//! Background tile slots by scene (04 §7 ▸ Tile data under `seamless`;
//! 06 ▸ Memory layout ▸ VRAM, Revision 1929): which background ids each
//! tileset's tiles take, which tilesets each scene holds, and so the
//! **stream set** of each pair of scenes a `goto X seamless` can join, the
//! tiles of the new scene not already in their slots. One function of the
//! typed AST that both executors read: the lowering numbers the maps and
//! loads the runs from it, and the interpreter's stream counts are
//! [`TileSlots::stream_tiles`], so what decides when `loading` ends cannot
//! drift between them.
//!
//! - **A scene holds the tilesets of the maps its `map` setting can show**
//!   (every option of a chosen map).
//! - **Resident**: tilesets that total [`SCOPE_ABOVE`] tiles or fewer are
//!   all loaded at power-on, each in slots of its own in declaration order,
//!   and no scene change moves a tile (the layout every game has had).
//! - **Scoped**: past that no layout holds them all, so a tileset has the
//!   one run of slots first fit gives it among the tilesets sharing a scene
//!   with it, and tilesets no scene shares overlap. A plain scene start
//!   loads the scene's tilesets with the display off; a seamless one
//!   streams the new scene's tilesets that the old does not hold, each
//!   tileset whole, since one tileset has one place in every scene.
//!
//! The counts never depend on `base` or on where a tileset lands; only the
//! slots do, so a host with no font to number (`ldh run`) gets the
//! ROM's counts from any `base`.

use crate::ast::{AssetData, AssetId, Program};

/// The most tile slots a background map indexes.
pub const BACKGROUND_SLOTS: usize = 256;

/// Tilesets totaling more than this many tiles are scoped to scenes: what
/// is left of the 256 ids with only the blank tile placed. A game whose
/// tilesets total no more has them all resident, as before.
pub const SCOPE_ABOVE: usize = BACKGROUND_SLOTS - 1;

/// The most tilesets one scene holds (the cartridge keeps a list of 16).
pub const MAX_SCENE_SETS: usize = 16;

/// A tileset placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    pub tileset: AssetId,
    /// Tiles from `base` to its first tile.
    pub offset: usize,
    /// Its tiles: kinds times the tiles a kind takes (a `cell 16` kind
    /// takes four), not counting alignment.
    pub tiles: usize,
    /// Pixels a cell is on a side in the maps that draw it (8 or 16).
    pub cell: u8,
}

/// Why no layout was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotError {
    /// Maps of two cell sizes draw one tileset; the name is the second
    /// map's.
    CellSizes { map: String },
    /// A scene holds more than [`MAX_SCENE_SETS`] tilesets.
    TooManySets { scene: String, sets: usize },
}

/// The slots of a program's tilesets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSlots {
    /// Whether tilesets are scoped to scenes (a stream set can be
    /// non-empty) or all resident.
    pub scoped: bool,
    /// The tilesets any map draws, in placement order: declaration order
    /// of their first map when resident.
    pub sets: Vec<Set>,
    /// By typed scene index, the indices into `sets` the scene holds,
    /// ascending.
    pub scenes: Vec<Vec<usize>>,
    /// Tiles from `base` to the end of the last tileset: what the pictures
    /// and the canvases are placed past.
    pub width: usize,
}

impl TileSlots {
    /// Tiles scene `scene` holds.
    pub fn scene_tiles(&self, scene: usize) -> usize {
        self.held(scene).map(|s| self.sets[s].tiles).sum()
    }

    fn held(&self, scene: usize) -> impl Iterator<Item = usize> + '_ {
        self.scenes.get(scene).into_iter().flatten().copied()
    }

    /// The tilesets (indices into `sets`) a seamless change from scene
    /// `from` to scene `to` streams: those `to` holds and `from` does not,
    /// in `sets` order; none when tilesets are resident.
    pub fn stream_sets(&self, from: usize, to: usize) -> Vec<usize> {
        if !self.scoped {
            return Vec::new();
        }
        let old: Vec<usize> = self.held(from).collect();
        self.held(to).filter(|s| !old.contains(s)).collect()
    }

    /// The tiles of that change's stream set.
    pub fn stream_tiles(&self, from: usize, to: usize) -> usize {
        (self.stream_sets(from, to).into_iter())
            .map(|s| self.sets[s].tiles)
            .sum()
    }
}

/// Whether some `animtiles` animates tileset `tileset`.
fn animated(p: &Program, tileset: AssetId) -> bool {
    p.assets
        .iter()
        .any(|a| matches!(&a.data, AssetData::AnimTiles(t) if t.tileset == tileset))
}

/// The tilesets of scene `scene`'s maps, in the order its options name them.
fn scene_tilesets(p: &Program, scene: usize) -> Vec<AssetId> {
    let Some((maps, _)) = crate::spawns::map_options(p, &p.scenes[scene]) else {
        return Vec::new();
    };
    let mut out: Vec<AssetId> = Vec::new();
    for a in maps {
        if let Some(AssetData::Map(m)) = p.assets.get(a.index()).map(|x| &x.data)
            && !out.contains(&m.tileset)
        {
            out.push(m.tileset);
        }
    }
    out
}

/// The tilesets' slots, with the first at `base`'s tile (`base` decides
/// only an `animtiles` tileset's alignment: a `cell 16` one an animation
/// animates starts at a multiple of 4 ids, so each base's 64 bytes lie
/// within one page).
pub fn place(p: &Program, base: usize) -> Result<TileSlots, SlotError> {
    // Each tileset a map draws: its cell size and kinds, in the order the
    // maps first name them.
    let mut tilesets: Vec<(AssetId, u8, usize)> = Vec::new();
    for d in &p.assets {
        let AssetData::Map(m) = &d.data else {
            continue;
        };
        match tilesets.iter().find(|(t, _, _)| *t == m.tileset) {
            Some(&(_, cell, _)) if cell != m.cell => {
                return Err(SlotError::CellSizes {
                    map: d.name.clone(),
                });
            }
            Some(_) => {}
            None => {
                let kinds = p
                    .assets
                    .get(m.tileset.index())
                    .map_or(0, |t| t.members.len());
                let per_kind = usize::from((m.cell / 8).max(1)).pow(2);
                tilesets.push((m.tileset, m.cell, kinds * per_kind));
            }
        }
    }
    let scene_sets: Vec<Vec<AssetId>> = (0..p.scenes.len()).map(|s| scene_tilesets(p, s)).collect();
    let total: usize = tilesets.iter().map(|&(_, _, n)| n).sum();
    let scoped = total > SCOPE_ABOVE;
    let mut sets: Vec<Set> = Vec::new();
    let width = if scoped {
        first_fit(p, base, &tilesets, &scene_sets, &mut sets)
    } else {
        let mut at = 0;
        for &(tileset, cell, tiles) in &tilesets {
            let per_kind = usize::from((cell / 8).max(1)).pow(2);
            if per_kind == 4 && animated(p, tileset) {
                at += (base + at).next_multiple_of(4) - (base + at);
            }
            sets.push(Set {
                tileset,
                offset: at,
                tiles,
                cell,
            });
            at += tiles;
        }
        at
    };
    let index = |t: AssetId| sets.iter().position(|s| s.tileset == t);
    let mut scenes = Vec::with_capacity(scene_sets.len());
    for (s, held) in scene_sets.iter().enumerate() {
        let mut v: Vec<usize> = held.iter().filter_map(|&t| index(t)).collect();
        v.sort_unstable();
        if scoped && v.len() > MAX_SCENE_SETS {
            return Err(SlotError::TooManySets {
                scene: p.scenes[s].name.clone(),
                sets: v.len(),
            });
        }
        scenes.push(v);
    }
    Ok(TileSlots {
        scoped,
        sets,
        scenes,
        width,
    })
}

/// Scoped placement: tilesets from the largest down (the first declared
/// among equals), each at the lowest tile where it overlaps none that a
/// scene also holds. Returns the width.
fn first_fit(
    p: &Program,
    base: usize,
    tilesets: &[(AssetId, u8, usize)],
    scene_sets: &[Vec<AssetId>],
    out: &mut Vec<Set>,
) -> usize {
    let mut order: Vec<usize> = (0..tilesets.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(tilesets[i].2));
    // The tilesets scenes hold; one no scene holds is never loaded, so it
    // overlaps everything at tile 0.
    let held = |t: AssetId| scene_sets.iter().any(|s| s.contains(&t));
    let shares =
        |a: AssetId, b: AssetId| scene_sets.iter().any(|s| s.contains(&a) && s.contains(&b));
    let mut placed: Vec<Set> = Vec::new();
    for i in order {
        let (tileset, cell, tiles) = tilesets[i];
        let per_kind = usize::from((cell / 8).max(1)).pow(2);
        let align = per_kind == 4 && animated(p, tileset);
        let mut offset = 0;
        if held(tileset) {
            loop {
                if align {
                    offset += (base + offset).next_multiple_of(4) - (base + offset);
                }
                let clash = placed.iter().find(|o| {
                    shares(o.tileset, tileset)
                        && offset < o.offset + o.tiles
                        && o.offset < offset + tiles
                });
                match clash {
                    Some(o) => offset = o.offset + o.tiles,
                    None => break,
                }
            }
        }
        placed.push(Set {
            tileset,
            offset,
            tiles,
            cell,
        });
    }
    // The sets in declaration order, as the maps first name them.
    let mut width = 0;
    for &(t, _, _) in tilesets {
        if let Some(s) = placed.iter().find(|s| s.tileset == t) {
            if held(t) {
                width = width.max(s.offset + s.tiles);
            }
            out.push(s.clone());
        }
    }
    width
}
