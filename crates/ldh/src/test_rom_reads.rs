//! What `ldh test --on rom`'s machine reads beside the record (ldh-interp
//! observe.rs): the LIR's facts that turn the interpreter's screen and
//! maps into the ROM's bytes (the font's numbering, each tileset's first
//! tile, each map's cells, shadow and edit log, each canvas's first tile
//! slot), and the judgments made
//! with them: whether the ROM's tiles show a text, which tile a screen cell
//! holds, and which kind a map cell holds where the ROM stands.

use std::collections::HashMap;

use ldh_interp::{Cell, RomOutcome};
use ldh_ir::ast::{self, AssetData};
use ldh_ir::lir::{self, BLANK_TILE, FIRST_GLYPH};
use ldh_oracle::gbcli::{Serve, read_memory};

/// The first hardware map's first cell: what a read of the maps starts at.
pub(crate) const MAPS: u16 = 0x9800;
/// Both hardware maps' bytes.
pub(crate) const MAPS_LEN: u32 = 0x800;
/// BGP: 0 once a fade has lightened every shade to white.
pub(crate) const BGP: u16 = 0xFF47;

/// The LIR's facts the ROM side reads through.
pub(crate) struct Facts {
    font: Vec<char>,
    /// Each font's run of `font`, by its name (None the built-in), the
    /// game font's first; empty when every glyph is the game font's.
    runs: Vec<(Option<String>, u16, u16)>,
    /// Each declared font's name, by asset index, which a cell's font
    /// names.
    font_names: HashMap<usize, String>,
    maps: Vec<lir::Map>,
    /// Each tileset, by asset index: the tile its kind 0 shows, and
    /// whether its maps are `cell 16`.
    tilesets: HashMap<usize, (u8, bool)>,
    /// Each map, by index in `maps`: the scenes that show it, in whose
    /// arm of the union a `ram` map's shadow lives.
    shown_in: Vec<Vec<String>>,
    /// The tiles texts in a variable font own.
    owned: Option<lir::OwnedTiles>,
    /// Each canvas, by asset index: its tile 0's slot, its tiles after it
    /// (ldh-lower canvases.rs ▸ pictures, what a `blit` of it writes).
    canvases: HashMap<usize, u16>,
}

impl Facts {
    pub(crate) fn new(lir: &lir::Program, typed: &ast::Program) -> Facts {
        let mut tilesets = HashMap::new();
        for m in &lir.maps {
            let data = typed.assets.iter().find_map(|a| match &a.data {
                AssetData::Map(d) if a.name == m.name => Some(d),
                _ => None,
            });
            if let Some(d) = data {
                tilesets.insert(d.tileset.index(), (m.first_tile, d.cell == 16));
            }
        }
        let shown_in = (0..lir.maps.len())
            .map(|h| {
                lir.scenes
                    .iter()
                    .filter(|s| {
                        s.map
                            .as_ref()
                            .is_some_and(|m| m.options.iter().any(|o| usize::from(o.map) == h))
                    })
                    .map(|s| s.name.clone())
                    .collect()
            })
            .collect();
        let font_names = typed
            .assets
            .iter()
            .enumerate()
            .filter(|(_, a)| matches!(a.data, AssetData::Font { .. }))
            .map(|(i, a)| (i, a.name.clone()))
            .collect();
        let canvases = (typed.assets.iter().enumerate())
            .filter(|(_, a)| matches!(a.data, AssetData::Canvas { .. }))
            .filter_map(|(i, a)| {
                let c = lir.canvases.iter().find(|c| c.name == a.name)?;
                Some((i, c.first_tile))
            })
            .collect();
        Facts {
            font: lir.font.clone(),
            runs: (lir.fonts.iter())
                .map(|r| (r.font.clone(), r.first, r.len))
                .collect(),
            font_names,
            maps: lir.maps.clone(),
            tilesets,
            shown_in,
            owned: lir.owned,
            canvases,
        }
    }

    /// Glyph `c`'s tile number in `font` (None the game font, as a cell
    /// keeps it), None for one the font does not hold.
    fn glyph(&self, c: char, font: Option<ast::AssetId>) -> Option<u8> {
        let (first, len) = match font {
            _ if self.runs.is_empty() => (u16::from(FIRST_GLYPH), self.font.len() as u16),
            None => (self.runs[0].1, self.runs[0].2),
            Some(f) => {
                let name = self.font_names.get(&f.index())?;
                let r = self.runs.iter().find(|r| r.0.as_ref() == Some(name))?;
                (r.1, r.2)
            }
        };
        let start = usize::from(first) - usize::from(FIRST_GLYPH);
        let run = self.font.get(start..start + usize::from(len))?;
        let i = run.iter().position(|&g| g == c)?;
        u8::try_from(usize::from(first) + i).ok()
    }

    /// The character tile `t` shows, in whichever font: None for a tile no
    /// glyph is.
    fn char_of(&self, t: u8) -> Option<char> {
        let i = usize::from(t).checked_sub(usize::from(FIRST_GLYPH))?;
        self.font.get(i).copied()
    }

    /// Whether `text` stands in consecutive cells of one of `rows` in the
    /// ROM's maps `vram` (from [`MAPS`]), BGP `bgp` not faded blank:
    /// screen.rs ▸ shown, which reads a cell's character in whatever font
    /// it is drawn, read through the fonts' numbering.
    pub(crate) fn shown(
        &self,
        text: &str,
        rows: &[Vec<Option<u16>>],
        vram: &[u8],
        bgp: u8,
    ) -> bool {
        if bgp == 0 {
            return false;
        }
        let want: Vec<char> = text.chars().collect();
        if want.is_empty() {
            return true;
        }
        rows.iter().any(|row| {
            let shown: Vec<Option<char>> = row
                .iter()
                .map(|a| a.and_then(|a| at(vram, a)).and_then(|t| self.char_of(t)))
                .collect();
            shown
                .windows(want.len())
                .any(|w| w.iter().zip(&want).all(|(s, c)| *s == Some(*c)))
        })
    }

    /// The tile a screen cell holding `c` shows on the ROM, or why the
    /// ROM side cannot say.
    pub(crate) fn tile(&self, c: Option<Cell>) -> Result<u8, String> {
        match c {
            None => Ok(BLANK_TILE),
            Some(Cell::Glyph(g, font)) => self
                .glyph(g, font)
                .ok_or_else(|| format!("glyph {g:?}, which the ROM's font does not hold")),
            Some(Cell::Tile {
                tiles,
                kind,
                cell16: false,
                ..
            }) => {
                let (first, _) = self
                    .tilesets
                    .get(&tiles.index())
                    .ok_or("a tileset no built map draws")?;
                u8::try_from(u16::from(*first) + kind).map_err(|_| "a tile past 255".to_owned())
            }
            Some(Cell::Tile { cell16: true, .. }) => {
                Err("a `cell 16` map's tiles, which the ROM side does not compare yet".into())
            }
            Some(Cell::Picture { .. }) => {
                Err("a `blit` picture, which the ROM side does not compare yet".into())
            }
            Some(Cell::Canvas { canvas, tile }) => {
                let first = self
                    .canvases
                    .get(&canvas.index())
                    .ok_or("a canvas the ROM does not build")?;
                u8::try_from(first + tile).map_err(|_| "a canvas tile past 255".to_owned())
            }
            Some(Cell::Owned(n)) => self
                .owned_tile(n)
                .ok_or_else(|| format!("owned tile {n}, which the ROM has none of")),
        }
    }

    /// The tile owned tile `n` of a text in a variable font is on the ROM
    /// (ldh-lower var_says.rs ▸ owned): right after the glyphs.
    pub(crate) fn owned_tile(&self, n: u16) -> Option<u8> {
        let o = self.owned?;
        (n < o.len)
            .then(|| u8::try_from(o.first + n).ok())
            .flatten()
    }

    /// The tile kind map `name`'s cell (`col`, `row`) holds where the ROM
    /// stands, in `scene`: its shadow's byte, its edit log's entry, or its
    /// ROM cell. A `ram` map's shadow is its scene's memory, another
    /// scene's while `scene` does not show it, so that read is refused.
    pub(crate) fn map_kind(
        &self,
        serve: &mut Serve,
        scene: &str,
        name: &str,
        col: u16,
        row: u16,
    ) -> Result<u8, String> {
        let (h, m) = self
            .maps
            .iter()
            .enumerate()
            .find(|(_, m)| m.name == name)
            .ok_or_else(|| format!("map {name}, which the ROM does not build"))?;
        if m.shadow.is_some() && !self.shown_in[h].iter().any(|s| s == scene) {
            return Err(format!(
                "it reads `ram` map {name}'s cell in scene {scene}, which does not show it, \
                 where the map's shadow on the ROM is another scene's memory"
            ));
        }
        if col >= u16::from(m.width) || row >= u16::from(m.height) {
            return Err(format!("a cell off map {name}"));
        }
        let index = usize::from(row) * usize::from(m.width) + usize::from(col);
        let read = |serve: &mut Serve, at: u16, len: u32| {
            read_memory(serve, at, len).map_err(|e| e.to_string())
        };
        if let Some(shadow) = m.shadow {
            return Ok(read(serve, shadow + index as u16, 1)?[0]);
        }
        if let Some(log) = m.edits {
            let bytes = read(serve, log.at, 1 + 3 * u32::from(log.capacity))?;
            let count = usize::from(bytes[0]).min(usize::from(log.capacity));
            let hit = bytes[1..1 + 3 * count]
                .chunks(3)
                .find(|e| u16::from(e[0]) == col && u16::from(e[1]) == row);
            if let Some(e) = hit {
                return Ok(e[2]);
            }
        }
        Ok(m.cells[index])
    }
}

/// The byte at `address` of the maps read from [`MAPS`].
pub(crate) fn at(vram: &[u8], address: u16) -> Option<u8> {
    vram.get(usize::from(address.checked_sub(MAPS)?)).copied()
}
/// `bytes` as `$xx` pairs, for a divergence's sides.
pub(crate) fn hex_bytes(bytes: &[u8]) -> String {
    let b: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    format!("${}", b.join(" "))
}

/// The interpreter's answer `value` to `path` against the ROM's.
pub(crate) fn agree(tick: u32, path: &str, value: bool, rom: bool) -> Result<(), RomOutcome> {
    if value == rom {
        return Ok(());
    }
    Err(RomOutcome::Diverged {
        tick,
        path: path.to_owned(),
        interpreter: value.to_string(),
        rom: rom.to_string(),
    })
}

/// `text`, a comparison of measurement `word` (`v` on the ROM) with
/// `other`, judged.
pub(crate) fn judge_measure(
    at: ldh_interp::Located,
    text: &str,
    word: &str,
    v: i64,
    cmp: ldh_interp::Cmp,
    other: i64,
    measure_left: bool,
) -> Result<(), RomOutcome> {
    let holds = if measure_left {
        cmp.holds(v, other)
    } else {
        cmp.holds(other, v)
    };
    if holds {
        return Ok(());
    }
    Err(RomOutcome::Failed {
        at,
        message: format!("{text} is false: {word} is {v} on the ROM"),
    })
}
