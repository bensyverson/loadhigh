//! What `ldh test --on both` holds the ROM's tile data to: the pixels the
//! interpreter draws. The record and the screen's map cells say which
//! tile a cell holds, never what is in the tile, so a ROM that never
//! loaded a tileset's art matched the interpreter on every compared byte
//! while it drew sprites and text on white (leaf RqAfSP). Two checks
//! close that: at power-on each tileset's tiles in video memory are the
//! art's, kind by kind; and when a test ends, each visible cell's tile
//! in the ROM holds the 16 bytes the interpreter's art gives the cell
//! (ldh-interp cell_art.rs ▸ `cell_tile`), the glyphs, the tiles of
//! every map and the pictures of every `blit` alike.

use ldh_interp::{Art, Cell, RomOutcome, cell_tile};
use ldh_ir::ast::{self, AssetData};
use ldh_ir::lir::{self, Program, background_address};

use crate::test_rom_reads::{at, hex_bytes};

/// Where the tile data starts: `$8000-$97FF`, which holds the objects'
/// 128 tiles and the background's 256 (a background id's place is
/// [`background_address`]).
pub const TILE_DATA: u16 = lir::TILE_DATA;
/// The tile data's bytes.
pub const TILE_DATA_LEN: u32 = lir::TILE_DATA_BYTES;
/// The bytes of one tile.
const TILE: usize = 16;

/// The interpreter's art and where the ROM numbers each tileset's tiles,
/// to hold the ROM's video memory to.
pub struct Looks {
    typed: ast::Program,
    /// None for a ROM built without art, which is held to nothing.
    art: Option<Art>,
    /// Each tileset a map draws and its kind 0's tile, from the maps the
    /// lowering made (`first_tile`), not from the run it loads: a
    /// lowering that forgot the run must still be held to the art.
    placed: Vec<(String, u8)>,
    /// In a program whose tilesets are scoped to scenes, the tilesets
    /// each scene holds, by scene name: only the ones the ROM powers on in
    /// are in video memory at power-on, the others overlapping them.
    held: Option<Vec<(String, Vec<String>)>>,
}

impl Looks {
    pub fn new(lir: &Program, typed: &ast::Program) -> Looks {
        Looks {
            typed: typed.clone(),
            art: None,
            placed: tilesets_placed(lir, typed),
            held: lir.tile_scopes.as_ref().map(|sc| {
                lir.scenes
                    .iter()
                    .zip(&sc.scenes)
                    .map(|(s, held)| {
                        let names = held.iter().map(|&i| sc.sets[i].tileset.clone());
                        (s.name.clone(), names.collect())
                    })
                    .collect()
            }),
        }
    }

    /// Holds the ROM to `art`.
    pub fn set_art(&mut self, art: Art) {
        self.art = Some(art);
    }

    /// Power-on's tile data `data` (from [`TILE_DATA`]) against each
    /// tileset's tiles by kind, as the interpreter's art gives them: with
    /// the tilesets scoped to scenes, those of scene `scene`, which the ROM
    /// powers on in.
    pub fn power_on(&self, data: &[u8], scene: &str) -> Result<(), RomOutcome> {
        let Some(art) = &self.art else {
            return Ok(());
        };
        let sets = ldh_assets::tilesets(&self.typed, art);
        let scoped = self.held.as_ref().map(|h| {
            h.iter()
                .find(|(s, _)| s == scene)
                .map_or(&[][..], |(_, t)| t)
        });
        for (name, first) in &self.placed {
            if scoped.is_some_and(|held| !held.contains(name)) {
                continue;
            }
            let Some(set) = sets.iter().find(|s| s.name == *name) else {
                continue;
            };
            for (i, want) in set.tiles.chunks(TILE).enumerate() {
                let Ok(id) = u8::try_from(usize::from(*first) + i) else {
                    continue;
                };
                let from = usize::from(background_address(id) - TILE_DATA);
                let got = data.get(from..from + TILE);
                if got != Some(want) {
                    return Err(diverged(
                        0,
                        format!(
                            "tileset {name}'s tile {i} at power-on (tile data ${:04X})",
                            usize::from(TILE_DATA) + from
                        ),
                        want,
                        got.unwrap_or(&[]),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Each of `cells` of the screen, with the ROM's map `maps` (from
    /// 0x9800) and tile data `data`: the tile the
    /// ROM's cell names holds the pixels the interpreter draws for it.
    /// A cell the interpreter never wrote is blank, as the ROM's cleared
    /// video memory leaves it (start-up clears it in every program); one
    /// with no pixels to compare (a canvas's, a variable font's owned
    /// tile, which `screen` compares) is passed.
    pub fn cells(
        &self,
        tick: u32,
        cells: &[(u16, Option<Cell>)],
        maps: &[u8],
        data: &[u8],
    ) -> Result<(), RomOutcome> {
        let Some(art) = &self.art else {
            return Ok(());
        };
        for &(a, cell) in cells {
            let want = match cell {
                None => Some([0; TILE]),
                Some(c) => cell_tile(&self.typed, art, c),
            };
            let (Some(want), Some(tile)) = (want, at(maps, a)) else {
                continue;
            };
            let from = usize::from(background_address(tile) - TILE_DATA);
            let got = data.get(from..from + TILE).unwrap_or(&[]);
            if got != want {
                return Err(diverged(
                    tick,
                    format!("the tile data of map cell ${a:04X} (tile {tile})"),
                    &want,
                    got,
                ));
            }
        }
        Ok(())
    }
}

fn diverged(tick: u32, path: String, want: &[u8], got: &[u8]) -> RomOutcome {
    RomOutcome::Diverged {
        tick,
        path,
        interpreter: hex_bytes(want),
        rom: hex_bytes(got),
    }
}

/// Each tileset some map of `lir` draws, with the tile its kind 0 shows.
fn tilesets_placed(lir: &Program, typed: &ast::Program) -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = Vec::new();
    for m in &lir.maps {
        let tileset = typed.assets.iter().find_map(|a| match &a.data {
            AssetData::Map(d) if a.name == m.name => Some(&typed.assets[d.tileset.index()].name),
            _ => None,
        });
        if let Some(name) = tileset
            && !out.iter().any(|(n, _)| n == name)
        {
            out.push((name.clone(), m.first_tile));
        }
    }
    out
}
