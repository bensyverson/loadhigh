//! What `ldh budget` says of a game's background tiles (06 ▸ Memory
//! layout ▸ VRAM, Revision 1929): per scene, the tiles of the tilesets it
//! holds and the tile each starts at, against the 256 the background
//! addresses, and whether the tilesets are all resident or scoped to
//! scenes (ldh-ir tile_slots.rs, the slots the lowering and the
//! interpreter share). Read from the typed program and the lowered one:
//! the tilesets a scene holds are ldh-ir's, each one's first tile the
//! lowering's.

use ldh_ir::ast::{self, AssetData};
use ldh_ir::lir;
use serde::Serialize;

use crate::measure::thousands;

/// The tiles each scene holds, None for a game with no map.
#[derive(Serialize)]
pub(crate) struct TileBudget {
    /// Whether the tilesets are scoped to scenes (a scene start loads its
    /// own, a seamless change streams the new scene's) or all resident.
    scoped: bool,
    scenes: Vec<SceneTiles>,
}

#[derive(Serialize)]
struct SceneTiles {
    scene: String,
    tiles: u32,
    tilesets: Vec<SetTiles>,
}

#[derive(Serialize)]
struct SetTiles {
    tileset: String,
    tiles: u32,
    first_tile: u16,
}

impl TileBudget {
    pub(crate) fn of(typed: &ast::Program, lir: &lir::Program) -> Option<TileBudget> {
        let slots = ldh_ir::tile_slots::place(typed, usize::from(lir::FIRST_GLYPH)).ok()?;
        // Each tileset's first tile: its first map's, in the lowering.
        let first = |tileset: ast::AssetId| {
            typed.assets.iter().find_map(|a| match &a.data {
                AssetData::Map(d) if d.tileset == tileset => lir
                    .maps
                    .iter()
                    .find(|m| m.name == a.name)
                    .map(|m| m.first_tile),
                _ => None,
            })
        };
        let scenes: Vec<SceneTiles> = typed
            .scenes
            .iter()
            .enumerate()
            .filter(|(s, _)| !slots.scenes[*s].is_empty())
            .map(|(s, scene)| {
                let tilesets: Vec<SetTiles> = slots.scenes[s]
                    .iter()
                    .map(|&i| {
                        let set = &slots.sets[i];
                        SetTiles {
                            tileset: typed.assets[set.tileset.index()].name.clone(),
                            tiles: set.tiles as u32,
                            first_tile: first(set.tileset).map_or(0, u16::from),
                        }
                    })
                    .collect();
                SceneTiles {
                    scene: scene.name.clone(),
                    tiles: tilesets.iter().map(|t| t.tiles).sum(),
                    tilesets,
                }
            })
            .collect();
        (!scenes.is_empty()).then_some(TileBudget {
            scoped: slots.scoped,
            scenes,
        })
    }

    /// As [`TileBudget::of`], only for tilesets scoped to scenes: what a
    /// build says, where a game whose tilesets are all resident has no
    /// scene tile counts worth a line.
    pub(crate) fn of_scoped(typed: &ast::Program, lir: &lir::Program) -> Option<TileBudget> {
        TileBudget::of(typed, lir).filter(|t| t.scoped)
    }

    /// The text report's lines.
    pub(crate) fn text(&self, out: &mut String) {
        out.push_str(if self.scoped {
            "background tiles by scene, tilesets scoped to scenes, of the 256 ids the background addresses:\n"
        } else {
            "background tiles by scene, tilesets all resident, of the 256 ids the background addresses:\n"
        });
        for s in &self.scenes {
            let each: Vec<String> = (s.tilesets.iter())
                .map(|t| {
                    format!(
                        "{} {} from tile {}",
                        t.tileset,
                        thousands(u64::from(t.tiles)),
                        t.first_tile
                    )
                })
                .collect();
            out.push_str(&format!(
                "  scene {}: {} ({})\n",
                s.scene,
                thousands(u64::from(s.tiles)),
                each.join(", ")
            ));
        }
    }
}
