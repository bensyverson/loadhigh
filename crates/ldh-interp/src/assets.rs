//! What the program reads from its assets as it runs, from the typed AST's
//! `AssetData` (leaf JOXGM2): a scene's `map` setting, which loads a `ram`
//! map's shadow and makes its legend spawns (legend.rs; 04 §7 ▸ A scene
//! resets itself at every start), `props_at`, `tile_at` and `settile` (05 ▸
//! std.platformer ▸ The one map read), and phase 6's animation step (04 §7
//! ▸ Animation).

use ldh_ir::ast::{self, AnimIx, AssetData, AssetId, MapCells, MapData, SceneId, SceneSetting};
use ldh_tables::{Scalar, Value};

use crate::error::{DebugCheck, Fault, R, Unsupported};
use crate::exec::Exec;
use crate::memory::{OwnerId, World};
use crate::model::Model;
use crate::screen::Cell;
use crate::trail::{Env, TrailLabel};
use crate::value::Val;

/// A map's cells: a row of tile kinds per row, None where the legend names
/// no kind.
pub type Grid = Vec<Vec<Option<u16>>>;

/// An animation's value: its index + 1, so an actor's `anim` none is 0
/// (forms.rs ▸ scalar).
pub fn anim_value(a: AnimIx) -> Val {
    Val::Num(Value::new(i64::from(a.0) + 1, Scalar::U8))
}

/// The map data of asset `a`, or the stop for a map whose cells the typed
/// AST does not hold (a map whose tileset is not known: 03 ▸ Asset
/// handles, a bare `map`).
pub fn map_data<'m>(model: &Model<'m>, a: AssetId, at: &str) -> R<&'m MapData> {
    match model.typed.assets.get(a.index()).map(|d| &d.data) {
        Some(AssetData::Map(m)) => Ok(m),
        _ => Err(Unsupported::new("a map whose cells the typed AST does not hold", at).into()),
    }
}

/// The cell at column `cx`, row `cy` of `grid`, if inside it.
fn at_cell(grid: &Grid, cx: i64, cy: i64) -> Option<Option<u16>> {
    let row = grid.get(usize::try_from(cy).ok()?)?;
    row.get(usize::try_from(cx).ok()?).copied()
}

/// What `settile` on a map that declares neither `ram` nor `edits` stops
/// as: D-MAP-NEEDS-STORAGE's to refuse.
const SETTILE_ROM: &str = "a `settile` on a map that declares neither `ram` nor `edits`";

/// What `settile` past the hardware map stops as.
const SETTILE_STREAMED: &str =
    "a `settile` past the hardware's tile map (the camera streamer's ring)";

/// What `settile` on a `double` map stops as: its writes go to the
/// `double` lane (04 §7 ▸ A back buffer), which queue.rs does not build.
const SETTILE_DOUBLE: &str = "a `settile` on a `double` map (the `double` lane)";

/// The stop for a cell whose legend entry names no tile kind: a named
/// point (`'p': point Start`), whose grammar has no place for one; a spawn
/// entry with none is D-LEGEND-NO-TILE (rulings ▸ Eighty-second round 5).
fn no_kind(at: &str) -> Fault {
    Unsupported::new(
        "a named point's map cell, which has no tile kind (question 434)",
        at,
    )
    .into()
}

impl<'a> Exec<'_, 'a> {
    /// `anim NAME` or `anim none`: the running actor's `anim` set, as an
    /// assignment sets it (logged, and restarting a different animation).
    pub(crate) fn anim_stmt(&mut self, a: Option<AnimIx>, at: &str) -> R<crate::exec::Flow<'a>> {
        let OwnerId::Actor { .. } = self.owner else {
            return Err(Unsupported::new("`anim` in a scene", at).into());
        };
        let i = self
            .owner_def(self.owner)
            .field("anim")
            .ok_or_else(|| Unsupported::new("an actor field", at))?;
        let v = a.map_or(Val::Num(Value::new(0, Scalar::U8)), anim_value);
        let place = crate::place::PlaceRef {
            root: crate::place::Root::Field(self.owner, i),
            path: Vec::new(),
        };
        self.write(&place, v, &mut Env::default(), at)?;
        Ok(crate::exec::Flow::Next)
    }

    /// A store of `new` at `p`, when `p` is an actor's `anim`: another
    /// animation than it holds restarts the cycle, and the one playing is a
    /// no-op, no store and so no write logged (04 §7 ▸ Animation, ruled).
    /// `none` over `none` is a store like any other, as S2 logged it: no
    /// animation is playing. True for that no-op.
    #[inline(never)]
    pub(crate) fn anim_store(&mut self, p: &crate::place::PlaceRef, new: &Val) -> bool {
        let crate::place::Root::Field(owner @ OwnerId::Actor { .. }, i) = p.root else {
            return false;
        };
        if !p.path.is_empty() || self.owner_def(owner).field("anim") != Some(i) {
            return false;
        }
        let Some(o) = self.world.owner_mut(owner) else {
            return false;
        };
        let none = Val::Num(Value::new(0, Scalar::U8));
        if o.fields.get(i) == Some(new) {
            return *new != none;
        }
        o.anim_t = 0;
        false
    }

    /// The current scene's map (`map`, or `Level.map` while `Level` runs).
    pub(crate) fn scene_map(&self, scene: Option<SceneId>, at: &str) -> R<Val> {
        if scene.is_some_and(|s| s.index() != self.world.scene_index) {
            return Err(Unsupported::new("a scene's map while another scene runs", at).into());
        }
        self.world
            .scene_map
            .map(Val::Asset)
            .ok_or_else(|| Unsupported::new("the map of a scene that shows none", at).into())
    }

    /// The cells `a` holds now: its shadow, once written or loaded, else
    /// its data.
    fn grid(&self, a: AssetId, at: &str) -> R<&Grid> {
        Ok(self.world.grid(a, map_data(self.model, a, at)?))
    }

    /// `props_at(m, cx, cy)`: the cell's tile's properties, a `TileProps`
    /// (05: a column outside the map is `solid`; otherwise a row outside it
    /// has no properties).
    pub(crate) fn props_at(&self, m: &Val, cx: i64, cy: i64, at: &str) -> R<Val> {
        let Val::Asset(a) = m else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let names = &self.model.typed.tile_props;
        let mut props = vec![false; names.len()];
        let data = map_data(self.model, *a, at)?;
        let grid = self.grid(*a, at)?;
        let width = grid.first().map_or(0, Vec::len);
        if usize::try_from(cx).map_or(true, |c| c >= width) {
            if let Some(i) = names.iter().position(|n| n == "solid") {
                props[i] = true;
            }
        } else if let Some(cell) = at_cell(grid, cx, cy) {
            let kind = cell.ok_or_else(|| no_kind(at))?;
            if let Some(AssetData::Tiles { props: set }) = self
                .model
                .typed
                .assets
                .get(data.tileset.index())
                .map(|d| &d.data)
            {
                for p in set.iter().filter(|p| p.kinds.contains(&kind)) {
                    props[p.prop.index()] = true;
                }
            }
        }
        Ok(Val::Record(
            props
                .into_iter()
                .map(|b| Val::Num(Value::bool(b)))
                .collect(),
        ))
    }

    /// A test's read of map `m`'s cell, logged for the companion while it
    /// judges (observe.rs); a cell off the map reads no memory.
    pub(crate) fn observe_cell(&mut self, m: &Val, cx: i64, cy: i64, at: &str) {
        let Val::Asset(a) = m else { return };
        if self.world.observed.is_none() {
            return;
        }
        let kind = match self.grid(*a, at) {
            Ok(grid) => at_cell(grid, cx, cy).flatten(),
            Err(_) => None,
        };
        if let Some(kind) = kind {
            crate::observe::tile(self.model, self.world, *a, (cx, cy), kind);
        }
    }

    /// `tile_at(m, cx, cy)`: the cell's tile kind; a cell outside the map
    /// is a precondition the interpreter checks (05).
    pub(crate) fn tile_at(&self, m: &Val, cx: i64, cy: i64, at: &str) -> R<Val> {
        let Val::Asset(a) = m else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let grid = self.grid(*a, at)?;
        let cell = outside(grid, cx, cy)?;
        let kind = cell.ok_or_else(|| no_kind(at))?;
        Ok(Val::Num(Value::new(i64::from(kind), Scalar::U8)))
    }

    /// `settile(m, cx, cy, tile)`: the cell of a `ram` map's shadow, or of
    /// an `edits` map's log (edits.rs), its write logged where the record
    /// traces the cell, and one visible-lane entry of one byte (04 §7).
    pub(crate) fn settile(&mut self, vals: &[Val], at: &str) -> R<()> {
        let [Val::Asset(a), cx, cy, Val::Num(tile)] = vals else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let (a, cx, cy) = (*a, cx.int(at)?, cy.int(at)?);
        self.set_cell(a, (cx, cy), Some(tile.raw()), at)
    }

    /// `repaint(m, cx, cy)`: `settile(m, cx, cy, tile_at(m, cx, cy))`, the
    /// cell's own current kind written back, with `settile`'s stops (a
    /// map with no storage, a `double` map, a cell off the map).
    pub(crate) fn repaint(&mut self, vals: &[Val], at: &str) -> R<()> {
        let [Val::Asset(a), cx, cy] = vals else {
            return Err(Unsupported::new(crate::value::MISTYPED, at).into());
        };
        let (a, cx, cy) = (*a, cx.int(at)?, cy.int(at)?);
        self.set_cell(a, (cx, cy), None, at)
    }

    /// The cell (`cx`, `cy`) of map `a` set to `tile` (`settile`), or, for
    /// None, to the kind it holds now (`repaint`).
    fn set_cell(&mut self, a: AssetId, (cx, cy): (i64, i64), tile: Option<i64>, at: &str) -> R<()> {
        let data = map_data(self.model, a, at)?;
        let not_built = match (data.storage.cells, data.storage.double) {
            (MapCells::Rom, _) => Some(SETTILE_ROM),
            (_, true) => Some(SETTILE_DOUBLE),
            (MapCells::Ram | MapCells::Edits(_), false) => None,
        };
        if let Some(what) = not_built {
            return Err(Unsupported::new(what, at).into());
        }
        outside(&data.rows, cx, cy)?;
        let tile = match tile {
            Some(t) => t,
            None => {
                let cell = outside(self.grid(a, at)?, cx, cy)?;
                i64::from(cell.ok_or_else(|| no_kind(at))?)
            }
        };
        let kind = u16::try_from(tile).map_err(|_| Unsupported::new(crate::value::MISTYPED, at))?;
        let name = &self.model.typed.assets[a.index()].name;
        if let MapCells::Edits(n) = data.storage.cells {
            // Inside the map, checked above.
            let cell = (cx as u16, cy as u16);
            crate::edits::log(self.world, (a, name, &data.rows), n, cell, kind)?;
        } else {
            let shadow = self.world.maps[a.index()].get_or_insert_with(|| data.rows.clone());
            shadow[cy as usize][cx as usize] = Some(kind);
        }
        let path = format!("maps.{name}.r{cy}c{cx}");
        if self
            .world
            .shape
            .cells
            .iter()
            .any(|(m, r, c)| m == name && i64::from(*r) == cy && i64::from(*c) == cx)
        {
            self.log_path(path);
        }
        self.queue_cell(a, data, kind, (cx, cy), at)
    }

    /// A map cell's write through the queue: one byte at a `cell 8` map's
    /// cell, and a `cell 16` map's cell as its two rows of two tiles, two
    /// entries of two bytes (open question 451). A map the scene does not
    /// show queues nothing (question 80 (3)). The map sits at the top left
    /// of the first hardware map; one longer than it is the camera
    /// streamer's ring, where a cell is written at its ring cell while the
    /// ring holds it, and not at all otherwise (stream_lines.rs ▸
    /// ring_cell); a `ram` map past the hardware map is not streamed
    /// (question 80 (4)).
    #[inline(never)]
    pub(crate) fn queue_cell(
        &mut self,
        a: AssetId,
        data: &MapData,
        kind: u16,
        (cx, cy): (i64, i64),
        at: &str,
    ) -> R<()> {
        if self.world.scene_map != Some(a) {
            return Ok(());
        }
        let tiles = i64::from(data.cell / 8).max(1);
        let maps = self.model.profile().maps;
        let (col, row) = if crate::stream::ring_needed(self.model, data) == Ok(true) {
            // A ring-held map is `cell 8`, its cell within its u16 size.
            let ring =
                crate::stream_lines::ring_cell(self.model, self.world, a, cx as u16, cy as u16);
            match ring {
                Some((c, r)) => (i64::from(c), i64::from(r)),
                None => return Ok(()),
            }
        } else {
            (cx * tiles, cy * tiles)
        };
        for r in 0..tiles {
            let address = u16::try_from(col)
                .ok()
                .zip(u16::try_from(row + r).ok())
                .and_then(|(c, row)| maps.cell_address(0, c, row))
                .filter(|_| col + tiles <= i64::from(maps.width_tiles))
                .ok_or_else(|| Unsupported::new(SETTILE_STREAMED, at))?;
            let cells: Vec<Cell> = (0..tiles)
                .map(|c| Cell::Tile {
                    tiles: data.tileset,
                    kind,
                    cell16: tiles == 2,
                    col: c as u8,
                    row: r as u8,
                })
                .collect();
            self.queue_write(
                ldh_target::Write {
                    address,
                    length: tiles as u16,
                },
                Some(&cells),
            )?;
        }
        Ok(())
    }
}

/// The cell at (`cx`, `cy`), or the bounds check for one outside the map.
fn outside(grid: &Grid, cx: i64, cy: i64) -> R<Option<u16>> {
    let width = grid.first().map_or(0, Vec::len);
    if usize::try_from(cy).map_or(true, |r| r >= grid.len()) {
        return Err(DebugCheck::Bounds {
            index: cy,
            len: grid.len(),
        }
        .into());
    }
    at_cell(grid, cx, cy).ok_or_else(|| {
        DebugCheck::Bounds {
            index: cx,
            len: width,
        }
        .into()
    })
}

/// A scene's settings at its start, after its fields (S2's order): `map`
/// shows its map, loading a `ram` map's shadow from the map's data and
/// making its legend spawns in reading order, live for the scene's first
/// tick (04 §7 ▸ A scene resets itself at every start); `hud` reserves rows
/// that only drawing reads, and `voices` the voices std.sound's calls may
/// act on (sound.rs), and `raster` the bands phase 6 fills (raster.rs).
/// `sprites cycle`'s state resets, for every scene (cycle.rs).
pub fn start_settings<'a>(model: &Model<'a>, world: &mut World<'a>, index: usize) -> R<()> {
    let typed = model.typed;
    let decl = &typed.scenes[index];
    // `sprites cycle`'s state resets at each scene start (04 §7 ▸ Sprites),
    // and a scene with none has none.
    world.cycling = crate::cycle::start(model, index);
    for s in &decl.settings {
        match s {
            SceneSetting::Map(e) => {
                let mut exec = Exec {
                    model,
                    world: &mut *world,
                    owner: OwnerId::Scene,
                    label: None,
                    running: crate::exec::Running::Trail,
                    tear: crate::trail::Opted::default(),
                };
                let at = exec.text(&e.origin);
                let Val::Asset(a) = exec.value(e, &mut Env::default(), 0)? else {
                    return Err(Unsupported::new(crate::value::MISTYPED, at).into());
                };
                let data = map_data(model, a, at)?;
                world.scene_map = Some(a);
                if data.storage.cells == MapCells::Ram {
                    world.maps[a.index()] = Some(data.rows.clone());
                }
                crate::stream::start(model, world, a, data, at)?;
            }
            // The box `say` and `dialog` draw into (waits.rs), and the
            // rows the screen shows of the fixed layer (screen.rs); a
            // raster's bands are filled in each tick's phase 6 (raster.rs).
            SceneSetting::Hud { .. }
            | SceneSetting::Messages { .. }
            | SceneSetting::Voices(_)
            | SceneSetting::Raster(_) => {}
            // Its state is reset above, and phase 6 runs it (cycle.rs).
            SceneSetting::SpritesCycle { .. } => {}
        }
    }
    Ok(())
}

/// Phase 6's animation step (04 §7 ▸ Animation, 09 ▸ Animations): each
/// live actor playing an animation, visible and not frozen by a suspension steps
/// its counter, then shows the frame the count reaches. The counter steps
/// before the frame is chosen, as S7's `DrawActor16` does, so a cycle's
/// first frame shows `every − 1` ticks the first time round; a new
/// animation restarts it (place.rs ▸ write).
pub fn anim_step<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let order = world.spawn_order.clone();
    for (g, s) in order {
        let owner = OwnerId::Actor { group: g, slot: s };
        if !world.runs(owner) || world.frozen(owner, TrailLabel::Main) {
            continue;
        }
        let def = &model.kinds[model.groups[g].kind];
        let (Some(sprite), Some(anim_f), Some(frame_f)) =
            (def.sprite, def.field("anim"), def.field("frame"))
        else {
            continue;
        };
        let Some(actor) = world.groups[g].slots[s].as_mut() else {
            continue;
        };
        // A hidden actor's counter holds, as S2's does (rulings ▸
        // Eighty-third round 2).
        if let Some(Val::Num(v)) = def.field("visible").map(|i| &actor.state.fields[i])
            && v.raw() == 0
        {
            continue;
        }
        let Val::Num(a) = actor.state.fields[anim_f] else {
            continue;
        };
        let Some(ix) = usize::try_from(a.raw() - 1).ok() else {
            continue;
        };
        let Some(AssetData::Sprite { anims, .. }) =
            model.typed.assets.get(sprite.index()).map(|d| &d.data)
        else {
            continue;
        };
        let Some(anim) = anims.get(ix) else { continue };
        let at = def.name;
        let every = anim.every;
        // The checker holds a cycle to 65,535 ticks and `every` to 1 or more
        // (D-COUNT-RANGE, rulings ▸ Eighty-second round 9), which the
        // 2-byte counter 09 budgets holds; the count is stepped in 64 bits
        // all the same.
        let n = (anim.frames.len() as u64).max(1);
        let cycle = u64::from(every) * n;
        let t = (u64::from(actor.state.anim_t) + 1) % cycle;
        actor.state.anim_t = u32::try_from(t)
            .map_err(|_| Unsupported::new("an animation cycle past 2^32 ticks", at))?;
        let frame = anim.frames[((t / u64::from(every)) % n) as usize];
        actor.state.fields[frame_f] = Val::Num(Value::new(i64::from(frame), Scalar::U8));
    }
    Ok(())
}

/// The first frame of the animation `value` names for an actor drawn with
/// `sprite`, + 1: S7's encoding of `anim`, which the frozen platformer
/// traces carry (project/gotchas.md, 2026-11-13); 0 for none.
pub fn traced_anim(typed: &ast::Program, sprite: Option<AssetId>, value: i64) -> i64 {
    let Some(ix) = usize::try_from(value - 1).ok() else {
        return 0;
    };
    match sprite
        .and_then(|s| typed.assets.get(s.index()))
        .map(|d| &d.data)
    {
        Some(AssetData::Sprite { anims, .. }) => anims
            .get(ix)
            .and_then(|a| a.frames.first())
            .map_or(value, |f| i64::from(*f) + 1),
        _ => value,
    }
}
