//! A map's legend spawns at the scene's start (05 ▸ Spawn points in
//! maps; 04 §7 ▸ A scene resets itself): each at its cell, with `pos` the
//! cell's top-left pixel and std.grid's `cell` its coordinates, then the
//! entry's arguments; a full `recycle` pool replaces its oldest member in
//! legend order (04 §3 ▸ Recycling pools). A map wider than the screen
//! has spawn points the camera streamer arms (stream.rs), and one taller
//! than it stops, since no part settles a vertical band.

use ldh_ir::ast::{self, MapData};

use crate::error::{Fault, R, Unsupported};
use crate::exec::Exec;
use crate::lifecycle::start_state;
use crate::memory::{Actor, OwnerId, World};
use crate::model::Model;
use crate::trail::Env;
use crate::value::{Storage, Val, store_as};

/// What a legend spawn of a map taller than the screen stops as: such a
/// map's points are the camera streamer's (05 ▸ Spawn points in maps),
/// whose band 05 gives for columns alone (question 728).
pub const STREAMED_SPAWNS: &str = "a legend spawn in a map taller than the screen (the camera streamer's band has no rows: question 728)";

/// The legend's spawns in reading order, live at once (04 §7 ▸ A scene
/// resets itself), each made by `Exec::legend_spawn`, for a map no larger
/// than the target's screen. A taller one stops (question 728); a wider
/// one's points are the camera streamer's (stream.rs ▸ start), and making
/// every one at the start would be another meaning.
pub fn legend_spawns<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
    data: &'a MapData,
    at: &str,
) -> R<()> {
    if data.spawns.is_empty() {
        return Ok(());
    }
    let target = model
        .typed
        .game
        .as_ref()
        .map_or(ldh_ir::ast::Target::Dmg, |g| g.target);
    let screen = target.profile().screen;
    let cell = u64::from(data.cell);
    let width = data.rows.first().map_or(0, Vec::len) as u64 * cell;
    let height = data.rows.len() as u64 * cell;
    if width > u64::from(screen.width_px()) || height > u64::from(screen.height_px()) {
        return Err(Unsupported::new(STREAMED_SPAWNS, at).into());
    }
    let mut exec = Exec {
        model,
        world,
        owner: OwnerId::Scene,
        label: None,
        running: crate::exec::Running::Trail,
        tear: crate::trail::Opted::default(),
    };
    for s in &data.spawns {
        exec.legend_spawn(s, data.cell, at)?;
    }
    Ok(())
}

impl<'a> Exec<'_, 'a> {
    /// Legend spawn `s` of a `cell`-pixel map at the scene's start (05 ▸
    /// Spawn points in maps): a slot reserved as a spawn statement's is,
    /// a full `recycle` pool replacing its oldest member, legend spawns
    /// counting in legend order (04 §3 ▸ Recycling pools), and any other
    /// full pool making none; the defaults; `pos` the cell's top-left
    /// pixel and, where the kind has a `cell: Cell`, `cell` the cell's
    /// coordinates; then the entry's arguments, which override both. The
    /// actor is live at once, and its writes are the scene start's (or the
    /// streamer's in phase 5), so none is in the write log. Gives the
    /// actor made, None for a full pool.
    pub(crate) fn legend_spawn(
        &mut self,
        s: &'a ast::LegendSpawn,
        cell: u8,
        at: &str,
    ) -> R<Option<OwnerId>> {
        let Some(g) = self.model.group(s.kind.index(), s.pool) else {
            return Err(Unsupported::new("a pool of that kind", at).into());
        };
        let free = self.world.groups[g].slots.iter().position(Option::is_none);
        let taken = match free {
            Some(s) => Some(s),
            None => self.recycle(g, at)?,
        };
        let Some(slot) = taken else {
            return Ok(None);
        };
        let def = &self.model.kinds[self.model.groups[g].kind];
        self.world.groups[g].slots[slot] = Some(Actor {
            state: start_state(def, Vec::new()),
            live: false,
            killed: false,
        });
        let id = OwnerId::Actor { group: g, slot };
        self.start_fields(id, def)?;
        let mut sets = Vec::new();
        let size = i64::from(cell);
        let (x, y) = (i64::from(s.col) * size, i64::from(s.row) * size);
        let pos = def
            .field("pos")
            .ok_or_else(|| Unsupported::new("an actor field", at))?;
        sets.push((
            pos,
            Val::Vec2(
                ldh_tables::Value::new(x << 8, ldh_tables::Scalar::Px),
                ldh_tables::Value::new(y << 8, ldh_tables::Scalar::Px),
            ),
        ));
        if let Some(c) = def.field("cell")
            && let Some(v) = self.legend_cell(&def.fields[c].storage, s, at)?
        {
            sets.push((c, v));
        }
        for a in &s.args {
            let i = def.position(a.field);
            let v = self
                .value(&a.value, &mut Env::default(), 0)
                .map_err(Fault::outside_trail)?;
            sets.push((i, store_as(v, &def.fields[i].storage, at)?));
        }
        if let Some(a) = self.world.groups[g].slots[slot].as_mut() {
            for (i, v) in sets {
                a.state.fields[i] = v;
            }
            a.live = true;
        }
        self.world.spawn_order.push((g, slot));
        Ok(Some(id))
    }

    /// The legend's value of a field stored as `storage` named `cell`, at
    /// `s`'s cell: `Cell(x: column, y: row)` where the field is std.grid's
    /// `Cell`, the protocols' `cell: Cell`; None for a field of another
    /// type, which the legend leaves alone.
    fn legend_cell(&self, storage: &Storage, s: &ast::LegendSpawn, at: &str) -> R<Option<Val>> {
        let Storage::Record(rid, subs) = storage else {
            return Ok(None);
        };
        let rec = &self.model.typed.records[rid.index()];
        let names: Vec<&str> = rec.fields.iter().map(|f| f.name.as_str()).collect();
        let [Storage::Scalar(sx), Storage::Scalar(sy)] = subs.as_slice() else {
            return Ok(None);
        };
        if rec.name != "grid.Cell" || names != ["x", "y"] {
            return Ok(None);
        }
        // A one-screen map's cells are within an `i8` (legend_spawns), so
        // this holds wherever a legend spawn is made today.
        let coord = |v: u16, scalar: ldh_tables::Scalar| {
            let c = ldh_tables::Value::new(i64::from(v), scalar);
            (c.raw() == i64::from(v))
                .then_some(c)
                .ok_or_else(|| Unsupported::new("a legend cell past `Cell`'s range", at))
        };
        Ok(Some(Val::Record(vec![
            Val::Num(coord(s.col, *sx)?),
            Val::Num(coord(s.row, *sy)?),
        ])))
    }
}
