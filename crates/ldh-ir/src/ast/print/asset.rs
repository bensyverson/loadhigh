//! An asset's data, printed as lines under its declaration: a sprite's
//! size, sheets and animations, a picture's size in tiles, a font's width,
//! an `animtiles`' frame lists and rate, a tileset's properties, a map's
//! options, its rows (runs of one kind as `kind*n`) and its legend spawns,
//! and an inline `sfx`'s tone (its notes in semitones above C1).

use super::super::asset::{
    AnimTiles, AssetData, FontWidth, GRAY_NAMES, MapCells, MapData, PaletteColor,
};
use super::super::call::{Spawn, SpawnTarget, Spawned};
use super::super::decl::AssetDecl;
use super::{Printer, nth};

impl Printer<'_> {
    /// The lines of `d`'s data, each at depth 1.
    pub(super) fn asset_data(&self, out: &mut String, d: &AssetDecl) {
        match &d.data {
            AssetData::None => {}
            AssetData::Sprite {
                anims,
                size,
                sheets,
            } => {
                let text = format!("size {}x{}", size.width, size.height);
                self.line(out, 1, &text, None);
                for s in sheets {
                    let text = format!("sheet {} from {:?}", s.target, s.path);
                    self.line(out, 1, &text, None);
                }
                for (i, a) in anims.iter().enumerate() {
                    let frames: Vec<String> = a
                        .frames
                        .iter()
                        .map(|f| nth(&d.members, usize::from(*f), |s| s))
                        .collect();
                    let name = nth(&d.anims, i, |s| s);
                    let every = format!(" every {}", a.every);
                    let text = format!("anim {name}: [{}]{every}", frames.join(", "));
                    self.line(out, 1, &text, None);
                }
            }
            AssetData::Tiles { props } => {
                for p in props {
                    let kinds: Vec<String> = p
                        .kinds
                        .iter()
                        .map(|k| nth(&d.members, usize::from(*k), |s| s))
                        .collect();
                    let prop = nth(&self.program.tile_props, p.prop.index(), |s| s);
                    self.line(
                        out,
                        1,
                        &format!("prop {prop}: [{}]", kinds.join(", ")),
                        None,
                    );
                }
            }
            AssetData::Picture { tiles } => {
                let text = format!("size {}x{} tiles", tiles.width, tiles.height);
                self.line(out, 1, &text, None);
            }
            AssetData::Canvas { size, saved } => {
                let saved = if *saved { " saved" } else { "" };
                let text = format!("size {}x{}{saved}", size.width, size.height);
                self.line(out, 1, &text, None);
            }
            AssetData::Font { width } => {
                let width = match width {
                    FontWidth::Fixed => "fixed",
                    FontWidth::Variable => "variable",
                };
                self.line(out, 1, &format!("width {width}"), None);
            }
            AssetData::AnimTiles(a) => self.animtiles(out, a),
            AssetData::Map(m) => self.map_data(out, m),
            AssetData::Palette { colors } => {
                let words: Vec<String> = colors
                    .iter()
                    .map(|c| match c {
                        PaletteColor::Gray(s) => GRAY_NAMES
                            .get(usize::from(*s))
                            .map_or_else(|| format!("gray {s}"), |g| (*g).to_owned()),
                        PaletteColor::Rgb([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}"),
                    })
                    .collect();
                self.line(out, 1, &format!("colors {}", words.join(", ")), None);
            }
            AssetData::Tone(t) => {
                let text = format!("tone {} to {} for {}", t.from, t.to, t.ticks);
                self.line(out, 1, &text, None);
            }
            AssetData::ShadePin { color, shade } => {
                let gray = GRAY_NAMES.get(usize::from(*shade)).copied().unwrap_or("?");
                let [r, g, b] = color;
                let text = format!("pins #{r:02x}{g:02x}{b:02x} to {gray}");
                self.line(out, 1, &text, None);
            }
        }
    }

    /// `animtiles of ts every 4: (lip, lip2) (body, body2)`.
    fn animtiles(&self, out: &mut String, a: &AnimTiles) {
        let set = self.program.assets.get(a.tileset.index());
        let kind = |k: &u16| match set {
            Some(s) => nth(&s.members, usize::from(*k), |m| m),
            None => format!("?{k}"),
        };
        let lists: Vec<String> = a
            .lists
            .iter()
            .map(|l| format!("({})", l.iter().map(kind).collect::<Vec<_>>().join(", ")))
            .collect();
        let set = set.map_or("?", |s| s.name.as_str());
        let text = format!("animtiles of {set} every {}: {}", a.every, lists.join(" "));
        self.line(out, 1, &text, None);
    }

    fn map_data(&self, out: &mut String, m: &MapData) {
        let set = self.program.assets.get(m.tileset.index());
        let mut storage = match m.storage.cells {
            MapCells::Rom => String::new(),
            MapCells::Ram => " ram".into(),
            MapCells::Edits(n) => format!(" edits {n}"),
        };
        if m.storage.double {
            storage.push_str(" double");
        }
        let width = m.rows.first().map_or(0, Vec::len);
        let text = format!(
            "cell {}{storage} tiles {} {width}x{}",
            m.cell,
            set.map_or_else(|| format!("?{}", m.tileset.index()), |a| a.name.clone()),
            m.rows.len()
        );
        self.line(out, 1, &text, None);
        let kind = |k: &Option<u16>| match (k, set) {
            (Some(k), Some(a)) => nth(&a.members, usize::from(*k), |s| s),
            (Some(k), None) => format!("?{k}"),
            (None, _) => "-".into(),
        };
        for (r, row) in m.rows.iter().enumerate() {
            let mut runs: Vec<String> = Vec::new();
            let mut i = 0;
            while i < row.len() {
                let n = row[i..].iter().take_while(|c| **c == row[i]).count();
                runs.push(match n {
                    1 => kind(&row[i]),
                    _ => format!("{}*{n}", kind(&row[i])),
                });
                i += n;
            }
            self.line(out, 1, &format!("row {r}: {}", runs.join(", ")), None);
        }
        for s in &m.spawns {
            // Printed as the spawn statement it acts as.
            let spawn = Spawn {
                kind: Spawned::Kind(s.kind),
                into: s.pool.map_or(SpawnTarget::Single, SpawnTarget::Pool),
                args: s.args.clone(),
            };
            let text = format!("{} at r{}c{}", self.spawn(&spawn), s.row, s.col);
            self.line(out, 1, &text, None);
        }
    }
}
