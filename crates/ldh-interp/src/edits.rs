//! The `edits N` log (04 §7 ▸ Logic-readable maps; 05 ▸ Camera and
//! streaming, ▸ Maps and their storage): a map too large to shadow keeps
//! its ROM data and a log of up to N `(cell, tile)` edits, which a read
//! and the streamer's columns patch the data with. A `settile` of a cell
//! already logged takes its new kind in place; one of a new cell past N is
//! D-MAP-EDITS-OVERFLOW, a debug error, never silent. The log outlives
//! the scene: 04 §7 ▸ A scene resets itself names `edits N` as how a game
//! keeps a level's edits across entries (05 Revision 563's readings).
//!
//! `clear_edits(m)` empties the log (question 730 (b), applied
//! provisionally, Ben leaning (b), not yet ruled): each logged cell reads
//! the map's data again, and where the scene shows the map it is queued
//! as a `settile` of that kind would be (assets.rs ▸ queue_cell), so a
//! cell off the ring is drawn from the data when its line comes in.
//!
//! The interpreter also keeps the patched cells as the map's grid in
//! `World::maps`, rebuilt from the log at every scene start, so `tile_at`,
//! `props_at`, the scene start's draw and the streamer's lines read them
//! as a `ram` map's shadow is read.

use ldh_ir::ast::{AssetData, AssetId, MapCells};

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::memory::World;
use crate::model::Model;
use crate::value::Val;

/// What `clear_edits` on a map with no `edits N` log stops as: there is
/// nothing to clear, D-MAP-NEEDS-STORAGE's kind, which the checker does
/// not build (as for a `settile` on a map with neither `ram` nor `edits`).
const CLEAR_NO_LOG: &str = "a `clear_edits` on a map that declares no `edits N` log";

/// What `clear_edits` on a `double` map stops as, as its `settile` does.
const CLEAR_DOUBLE: &str = "a `clear_edits` on a `double` map (the `double` lane)";

/// One map's log in the order its cells were first logged: column, row,
/// kind.
pub type EditLog = Vec<(u16, u16, u16)>;

/// Logs `kind` at cell (`cx`, `cy`) of `edits` map `a`, named `name`, of
/// `capacity` cells, and patches its grid; the cell is inside the map.
pub fn log(
    world: &mut World<'_>,
    (a, name, rows): (AssetId, &str, &crate::assets::Grid),
    capacity: u16,
    (cx, cy): (u16, u16),
    kind: u16,
) -> Result<(), DebugCheck> {
    let log = world.edit_logs.entry(a.index()).or_default();
    let full = log.len() >= usize::from(capacity);
    match log.iter_mut().find(|(c, r, _)| (*c, *r) == (cx, cy)) {
        Some(entry) => entry.2 = kind,
        None if full => {
            return Err(DebugCheck::MapEditsOverflow {
                map: name.into(),
                capacity,
            });
        }
        None => log.push((cx, cy, kind)),
    }
    let grid = world.maps[a.index()].get_or_insert_with(|| rows.clone());
    grid[usize::from(cy)][usize::from(cx)] = Some(kind);
    Ok(())
}

/// At a scene start, once every shadow is dropped: each `edits` map with a
/// log gets its grid back, its data patched by the log.
pub fn restore(model: &Model<'_>, world: &mut World<'_>) {
    for (&i, log) in &world.edit_logs {
        let Some(AssetData::Map(m)) = model.typed.assets.get(i).map(|d| &d.data) else {
            continue;
        };
        if !matches!(m.storage.cells, MapCells::Edits(_)) {
            continue;
        }
        let mut grid = m.rows.clone();
        for &(c, r, k) in log {
            if let Some(cell) = grid
                .get_mut(usize::from(r))
                .and_then(|row| row.get_mut(usize::from(c)))
            {
                *cell = Some(k);
            }
        }
        if let Some(slot) = world.maps.get_mut(i) {
            *slot = Some(grid);
        }
    }
}

impl Exec<'_, '_> {
    /// `clear_edits(m)`: `edits` map `m`'s log emptied, each cell it held
    /// back to the map's data, its write logged where the record traces
    /// the cell and queued as a `settile`'s is, in the order the cells
    /// were first logged.
    pub(crate) fn clear_edits(&mut self, m: &Val, at: &str) -> R<()> {
        let Val::Asset(a) = *m else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let data = crate::assets::map_data(self.model, a, at)?;
        if !matches!(data.storage.cells, MapCells::Edits(_)) {
            return Err(Unsupported::new(CLEAR_NO_LOG, at).into());
        }
        if data.storage.double {
            return Err(Unsupported::new(CLEAR_DOUBLE, at).into());
        }
        let log = self.world.edit_logs.remove(&a.index()).unwrap_or_default();
        if let Some(grid) = self.world.maps.get_mut(a.index()) {
            *grid = None;
        }
        let name = &self.model.typed.assets[a.index()].name;
        for (c, r, _) in log {
            let (cx, cy) = (i64::from(c), i64::from(r));
            let kind = data
                .rows
                .get(usize::from(r))
                .and_then(|row| row.get(usize::from(c)))
                .copied()
                .flatten()
                // No checked program has a cell without a kind (MapData).
                .unwrap_or(0);
            if self
                .world
                .shape
                .cells
                .iter()
                .any(|(m, rr, cc)| m == name && *rr == r && *cc == c)
            {
                self.log_path(format!("maps.{name}.r{r}c{c}"));
            }
            self.queue_cell(a, data, kind, (cx, cy), at)?;
        }
        Ok(())
    }
}
