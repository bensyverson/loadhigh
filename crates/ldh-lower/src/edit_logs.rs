//! `edits N` maps (04 §7 ▸ Logic-readable maps; 05 ▸ Camera and
//! streaming, Revision 563 (c); project/design/patterns.md Errata 72): which the
//! backend builds, and the program words their logs and the shown map's
//! handle take. The interpreter's twin is ldh-interp edits.rs.

use ldh_ir::ast::{AssetData, AssetId, MapCells};

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// Each `edits N` map of the program and its N, in declaration order,
/// refusing what the backend does not build: a `cell 16` or `double`
/// one, and a log past 255 cells (its count is a byte). One past the
/// hardware map is the camera streamer's ring where a scene shows it
/// (stream.rs).
pub(crate) fn edit_logs(m: &Model<'_>) -> Result<Vec<(AssetId, u8)>, LowerError> {
    let mut out = Vec::new();
    for (i, d) in m.p.assets.iter().enumerate() {
        let AssetData::Map(map) = &d.data else {
            continue;
        };
        let MapCells::Edits(n) = map.storage.cells else {
            continue;
        };
        let refuse = |what: String| LowerError::Unsupported {
            what,
            at: m.at(&d.origin),
        };
        if map.cell != 8 {
            // A log entry is one cell; the streamer's ring does not draw a
            // `cell 16` one, so only a map the hardware map holds whole.
            let hw = m.profile().maps;
            let side = usize::from(map.cell / 8).max(1);
            let width = map.rows.first().map_or(0, Vec::len) * side;
            if width > usize::from(hw.width_tiles)
                || map.rows.len() * side > usize::from(hw.height_tiles)
            {
                return Err(refuse(format!(
                    "a `cell {}` `edits` map past the hardware map (the camera streamer's ring)",
                    map.cell
                )));
            }
        }
        if map.storage.double {
            return Err(refuse("a `double` `edits` map".into()));
        }
        let n =
            u8::try_from(n).map_err(|_| refuse(format!("an `edits {n}` log (past 255 cells)")))?;
        out.push((AssetId(i as u32), n));
    }
    Ok(out)
}

/// The program words the maps take, with the `var`s: `wMapShown`, the
/// handle of the map a scene chose at its start (patterns.md Errata 36),
/// which a read of the scene's map loads, and which with an `edits` map
/// every scene start keeps ($FF for none), for a `settile` and
/// `clear_edits` to test before queueing a cell (ldh-gb maps.asm ▸
/// MapEditQueue); then each `edits` map's log, which outlives its scene
/// (04 §7 ▸ Logic-readable maps, Revision 571).
pub(crate) fn map_words(m: &Model<'_>) -> Result<Vec<(String, u16)>, LowerError> {
    let edits = edit_logs(m)?;
    let mut out = Vec::new();
    if crate::scene_maps::any_chosen(m) || !edits.is_empty() {
        out.push((crate::statics::MAP_SHOWN.to_owned(), 1));
    }
    if crate::scene_maps::default_writes(m) {
        out.push((crate::statics::MAP_HIDDEN.to_owned(), 1));
    }
    for (a, capacity) in edits {
        let name = format!("{}{}", crate::statics::EDIT_LOG, m.p.assets[a.index()].name);
        out.push((name, ldh_ir::lir::EditLog::bytes(capacity)));
    }
    Ok(out)
}

/// Each `edits` map's log where [`Statics`] placed it.
pub(crate) fn placed_logs(
    m: &Model<'_>,
    statics: &Statics,
) -> Result<Vec<(AssetId, ldh_ir::lir::EditLog)>, LowerError> {
    edit_logs(m)?
        .into_iter()
        .map(|(a, capacity)| {
            let name = format!("{}{}", crate::statics::EDIT_LOG, m.p.assets[a.index()].name);
            let w = statics
                .words
                .iter()
                .find(|w| w.name == name)
                .ok_or_else(|| LowerError::Internal(format!("no word {name}")))?;
            Ok((
                a,
                ldh_ir::lir::EditLog {
                    at: w.address,
                    capacity,
                },
            ))
        })
        .collect()
}

/// Whether map `a` declares an `edits N` log.
pub(crate) fn is_edits(m: &Model<'_>, a: AssetId) -> bool {
    matches!(
        m.p.assets.get(a.index()).map(|d| &d.data),
        Some(AssetData::Map(d)) if matches!(d.storage.cells, MapCells::Edits(_))
    )
}
