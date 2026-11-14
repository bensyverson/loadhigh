//! An asset's run-time data, printed as lines under its declaration: a
//! sprite's animations, a tileset's properties, a map's options, its rows
//! (runs of one kind as `kind*n`) and its legend spawns.

use super::super::asset::{AssetData, MapData, MapStorage};
use super::super::decl::AssetDecl;
use super::{Printer, nth};

impl Printer<'_> {
    /// The lines of `d`'s data, each at depth 1.
    pub(super) fn asset_data(&self, out: &mut String, d: &AssetDecl) {
        match &d.data {
            AssetData::None => {}
            AssetData::Sprite { anims } => {
                for (i, a) in anims.iter().enumerate() {
                    let frames: Vec<String> = a
                        .frames
                        .iter()
                        .map(|f| nth(&d.members, usize::from(*f), |s| s))
                        .collect();
                    let name = nth(&d.anims, i, |s| s);
                    let every = a.every.map_or_else(String::new, |n| format!(" every {n}"));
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
            AssetData::Map(m) => self.map_data(out, m),
        }
    }

    fn map_data(&self, out: &mut String, m: &MapData) {
        let set = self.program.assets.get(m.tileset.index());
        let storage = match m.storage {
            MapStorage::Rom => String::new(),
            MapStorage::Ram => " ram".into(),
            MapStorage::Edits(n) => format!(" edits {n}"),
            MapStorage::Double => " double".into(),
        };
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
            let k = nth(&self.program.kinds, s.kind.index(), |k| &k.name);
            let pool = s.pool.map_or_else(String::new, |p| {
                format!(" in {}", nth(&self.program.pools, p.index(), |p| &p.name))
            });
            let text = format!("spawn {k}{pool} at r{}c{}", s.row, s.col);
            self.line(out, 1, &text, None);
        }
    }
}
