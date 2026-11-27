//! Background tile animation (04 §7 ▸ Background tile animation; 06 ▸
//! Memory layout ▸ Tile animation, Revision 1771): each scene's
//! declarations, those of its map's tileset, as the shared schedule
//! ([`ldh_ir::animtiles`]) gives them, with where each base's tile data is
//! in video memory and where each frame's pixels are in ROM. The
//! interpreter's twin is ldh-interp animtiles.rs; the cartridge's is
//! ldh-gb's animtiles.asm.
//!
//! A scene shows the tileset of every map it can choose, which must be one
//! when it runs a declaration: a scene that can show maps of two tilesets
//! with an `animtiles` among them is refused, since which tileset's
//! declarations run is then the run time's choice.

use ldh_ir::animtiles::declarations;
use ldh_ir::ast::{AssetData, AssetId};
use ldh_ir::lir::{
    self, AnimBase, AnimDecl, AnimSet, AnimSource, AnimTiles, MAX_ANIM_DECLS, TileRun,
};

use crate::LowerError;
use crate::model::Model;

fn unsupported(what: String) -> LowerError {
    LowerError::Unsupported {
        what,
        at: String::new(),
    }
}

const TILE_BYTES: u32 = lir::TILE_BYTES as u32;

/// The program's tile animation, None where no scene runs a declaration.
/// `maps` and `runs` are the lowering's (maps.rs), whose `first_tile` and
/// runs say where each tileset's tiles are.
pub(crate) fn lir(
    m: &Model<'_>,
    maps: &[lir::Map],
    runs: &[TileRun],
) -> Result<Option<AnimTiles>, LowerError> {
    let mut sets: Vec<AnimSet> = Vec::new();
    let mut scenes: Vec<Option<usize>> = Vec::with_capacity(m.scenes.len());
    for si in 0..m.scenes.len() {
        scenes.push(scene_set(m, si, maps, runs, &mut sets)?);
    }
    Ok(scenes
        .iter()
        .any(Option::is_some)
        .then_some(AnimTiles { sets, scenes }))
}

/// Scene `si`'s set, found among `sets` or added to them.
fn scene_set(
    m: &Model<'_>,
    si: usize,
    maps: &[lir::Map],
    runs: &[TileRun],
    sets: &mut Vec<AnimSet>,
) -> Result<Option<usize>, LowerError> {
    let Some((shown, _)) = crate::scene_maps::options(m, si) else {
        return Ok(None);
    };
    let tilesets: Vec<AssetId> = shown
        .iter()
        .filter_map(|a| match &m.p.assets.get(a.index())?.data {
            AssetData::Map(d) => Some(d.tileset),
            _ => None,
        })
        .collect();
    let Some(&tileset) = tilesets.first() else {
        return Ok(None);
    };
    let decls = declarations(m.p, tileset);
    if decls.is_empty() {
        return Ok(None);
    }
    if tilesets.iter().any(|&t| t != tileset) {
        return Err(unsupported(format!(
            "scene `{}` can show maps of two tilesets, one of which has an `animtiles`",
            m.p.scenes[m.scenes[si].index()].name
        )));
    }
    if decls.len() > MAX_ANIM_DECLS {
        return Err(unsupported(format!(
            "{} `animtiles` declarations of one tileset (the cartridge keeps {MAX_ANIM_DECLS})",
            decls.len()
        )));
    }
    let Some(first) = maps
        .iter()
        .find(|x| x.name == m.p.assets[shown[0].index()].name)
    else {
        return Ok(None);
    };
    let per_kind = u32::from(first.tiles) * u32::from(first.tiles);
    let run = runs
        .iter()
        .position(|r| r.tileset == m.p.assets[tileset.index()].name);
    let source = |kind: u16| match run {
        Some(run) => AnimSource::Run {
            run,
            offset: (u32::from(kind) * per_kind * TILE_BYTES) as u16,
        },
        None => AnimSource::Blank,
    };
    let mut out = Vec::with_capacity(decls.len());
    for d in &decls {
        let bases = d
            .lists
            .iter()
            .map(|list| {
                let slot = u32::from(first.first_tile) + u32::from(list[0]) * per_kind;
                AnimBase {
                    // A kind's tiles are one run in video memory: a `cell 16`
                    // tileset an animation animates starts at a multiple of 4
                    // ids (maps.rs), and ids 127 and 128 split no multiple.
                    dest: lir::background_address(slot as u8),
                    bytes: (per_kind * TILE_BYTES) as u8,
                    frames: list.iter().map(|&k| source(k)).collect(),
                }
            })
            .collect();
        out.push(AnimDecl {
            every: d.every,
            first: d.every - d.offset,
            bases,
        });
    }
    let set = AnimSet { decls: out };
    let at = sets.iter().position(|s| *s == set).unwrap_or_else(|| {
        sets.push(set);
        sets.len() - 1
    });
    Ok(Some(at))
}
