//! The compared state at a tick boundary, copied out of the world cheaply
//! and built into a [`TraceRecord`] only when one is asked for (leaf
//! oyvY8P). A run keeps one at every boundary so a stop part way through a
//! tick still shows the last whole tick's state (07 Revision 34); building
//! the record itself, with its string-keyed maps, after every tick made
//! `ldh run` some six times slower (review rv77b F3).

use std::collections::BTreeMap;

use ldh_ir::ast::{RasterTarget, Stmt};
use ldh_ir::{ActorRecord, Backlog, Camera, Display, FieldWrite, RawValue, Stream, TraceRecord};

use crate::memory::{OwnerId, OwnerState, World};
use crate::model::Model;
use crate::queue::Shown;
use crate::raster::Bands;
use crate::trace::{actor_fields, fields};
use crate::trail::TrailLabel;
use crate::value::Val;
use crate::wlog::{TraceShape, statement_name};

/// A live actor's compared state.
#[derive(Default)]
struct ActorSnap {
    group: usize,
    slot: usize,
    generation: u32,
    fields: Vec<Val>,
}

/// An owner's trails' resume points.
struct OwnerAt<'a> {
    owner: OwnerId,
    trails: Vec<(TrailLabel, &'a Stmt)>,
}

/// What [`Snapshot::record`] reads, as raw values and statement
/// references; names and lines are looked up only when it is built.
#[derive(Default)]
pub struct Snapshot<'a> {
    ticks: u32,
    scene_index: usize,
    vars: Vec<Val>,
    scene_fields: Vec<Val>,
    /// Live actors in spawn order.
    actors: Vec<ActorSnap>,
    /// The scene's, then each live actor's, in the walk's order.
    at: Vec<OwnerAt<'a>>,
    /// Each walk group's live actors.
    live: Vec<u32>,
    rng: Vec<u16>,
    shown: Shown,
    /// The camera's `x` and `y`, raw.
    camera: (i64, i64),
    /// The write log, kept only when the shape asks for `wrote`.
    wlog: Vec<(String, &'a Stmt)>,
    /// Each of the shape's traced cells: None when its map has no shadow
    /// (or is no asset), else the cell's tile kind, if any.
    cells: Vec<Option<Option<u16>>>,
    /// The sound step's writes for the tick.
    sound: Vec<(u16, u8)>,
    /// The current song and its state (music.rs).
    music: crate::music::Current,
    /// Streaming's state (change.rs).
    stream: Stream,
    /// What the scene's bands gave each screen line, and the targets the
    /// scene shows (raster.rs).
    bands: Bands,
    band_targets: Vec<RasterTarget>,
    /// Each canvas's checksum and dirty tiles (canvas.rs).
    canvases: Vec<ldh_ir::CanvasRecord>,
}

impl<'a> Snapshot<'a> {
    /// The state `world` holds now.
    pub fn of(model: &Model<'_>, world: &World<'a>) -> Self {
        let mut s = Snapshot::default();
        s.take(model, world);
        s
    }

    /// Overwrites this snapshot with the state `world` holds now, reusing
    /// its buffers, so a run can take one after every tick.
    pub fn take(&mut self, model: &Model<'_>, world: &World<'a>) {
        self.ticks = world.ticks;
        self.scene_index = world.scene_index;
        self.vars.clone_from(&world.vars);
        self.scene_fields.clone_from(&world.scene.fields);

        let mut n = 0;
        for &(group, slot) in &world.spawn_order {
            let Some(a) = world.groups[group].slots[slot].as_ref().filter(|a| a.live) else {
                continue;
            };
            if n == self.actors.len() {
                self.actors.push(ActorSnap::default());
            }
            let snap = &mut self.actors[n];
            snap.group = group;
            snap.slot = slot;
            snap.generation = world.groups[group].generations[slot];
            snap.fields.clone_from(&a.state.fields);
            n += 1;
        }
        self.actors.truncate(n);

        // The scene, then each live actor in the walk's order, as
        // World::live lists them, without its allocation.
        let mut n = 0;
        self.take_at(n, OwnerId::Scene, &world.scene);
        n += 1;
        self.live.clear();
        for (group, g) in world.groups.iter().enumerate() {
            let mut live = 0;
            for (slot, a) in g.slots.iter().enumerate() {
                if let Some(a) = a.as_ref().filter(|a| a.live) {
                    self.take_at(n, OwnerId::Actor { group, slot }, &a.state);
                    n += 1;
                    live += 1;
                }
            }
            self.live.push(live);
        }
        self.at.truncate(n);
        self.rng.clear();
        self.rng.extend(world.rng.iter().map(|r| r.state()));
        self.shown = world.queue.shown();
        if let Val::Vec2(x, y) = &world.camera {
            self.camera = (x.raw(), y.raw());
        }
        self.sound.clone_from(&world.sound);
        self.music = world.music;
        self.stream = Stream {
            loading: world.change.is_some_and(|c| c.loading()),
            fade: world.change.and_then(|c| c.traced()),
            tiles: world.stream_left + crate::parts::waiting(world),
            sprites: if world.shape.stream {
                crate::parts::traced(model, world)
            } else {
                BTreeMap::new()
            },
        };
        self.bands.clone_from(&world.bands);
        self.canvases.clear();
        self.canvases
            .extend(world.canvases.iter().map(crate::canvas::Pixels::record));
        crate::raster::shown_targets(model, world.scene_index, &mut self.band_targets);
        self.wlog.clear();
        if world.shape.lines {
            self.wlog.clone_from(&world.wlog);
        }
        self.cells.clear();
        self.cells
            .extend(world.shape.cells.iter().map(|(name, r, c)| {
                let i = model.typed.assets.iter().position(|a| &a.name == name)?;
                // A map's shadow is its showing scene's (or one a `settile` or
                // a poke made): a map no scene shows has no cells in RAM to
                // trace, as S2 left it out (`maps: {}` in GameOver).
                let grid = world.maps.get(i).and_then(Option::as_ref)?;
                Some(
                    grid.get(usize::from(*r))
                        .and_then(|row| row.get(usize::from(*c)))
                        .copied()
                        .flatten(),
                )
            }));
    }

    /// Sets the `n`th owner's resume points, reusing its buffer.
    fn take_at(&mut self, n: usize, owner: OwnerId, state: &OwnerState<'a>) {
        if n == self.at.len() {
            self.at.push(OwnerAt {
                owner,
                trails: Vec::new(),
            });
        }
        let at = &mut self.at[n];
        at.owner = owner;
        at.trails.clear();
        at.trails.extend(state.at.iter().map(|(l, st)| (*l, *st)));
    }

    /// The trace's record of this state, carrying what `shape` asks for
    /// (the shape the snapshot was taken under).
    pub fn record(&self, model: &Model<'_>, shape: &TraceShape) -> TraceRecord {
        let actors = self
            .actors
            .iter()
            .map(|a| {
                let def = &model.kinds[model.groups[a.group].kind];
                ActorRecord {
                    fields: actor_fields(model.typed, def, &a.fields, shape.arrays),
                    // The ROM's 8-bit counter.
                    generation: a.generation as u8,
                    kind: def.name.to_owned(),
                    // Numbered across the kind's groups in walk order, as
                    // LIR and the layout map number them (06 Revision 181).
                    slot: (first_index(model, a.group) + a.slot) as u8,
                }
            })
            .collect();
        let at = self
            .at
            .iter()
            .map(|o| {
                let trails = o
                    .trails
                    .iter()
                    .map(|(label, stmt)| {
                        (label.to_string(), statement_name(model, stmt, shape.lines))
                    })
                    .collect();
                (self.owner_key(model, o.owner), trails)
            })
            .collect();
        let pools = model
            .groups
            .iter()
            .zip(&self.live)
            .filter_map(|(def, live)| def.pool.map(|p| (p.to_owned(), *live)))
            .collect();
        let mut rng = BTreeMap::from([("default".to_owned(), self.rng[0])]);
        for (def, s) in model.rngs.iter().zip(&self.rng[1..]) {
            rng.insert(def.name.to_owned(), *s);
        }
        let display = shape.display.then_some(Display {
            backlog: Backlog {
                double: 0,
                visible: self.shown.backlog,
            },
            blocked: u32::from(self.shown.blocked),
            pending: 0,
            shown: 0,
            tear: u32::from(self.shown.tear),
        });
        let wrote = shape.lines.then(|| {
            self.wlog
                .iter()
                .map(|(path, st)| FieldWrite {
                    path: path.clone(),
                    statement: statement_name(model, st, true),
                })
                .collect()
        });
        let scene = &model.scenes[self.scene_index];
        TraceRecord {
            actors,
            at,
            bands: crate::raster::traced(&self.bands, &self.band_targets),
            budget: None,
            camera: Camera {
                x: self.camera.0,
                y: self.camera.1,
            },
            canvases: crate::canvas::traced(model, &self.canvases)
                .map(|named| named.into_iter().collect()),
            display,
            maps: self.traced_cells(shape),
            measured: None,
            music: crate::music::traced(model, self.music),
            pools,
            rng,
            scene: scene.name.to_owned(),
            scene_fields: fields(model.typed, &scene.fields, &self.scene_fields, shape.arrays),
            sound: (!self.sound.is_empty()).then(|| self.sound.clone()),
            stream: shape.stream.then(|| self.stream.clone()),
            tick: self.ticks,
            vars: fields(model.typed, &model.vars, &self.vars, shape.arrays),
            wrote,
        }
    }

    /// The owner's key in `at`: the scene's or kind's name, with `[slot]`
    /// for a pooled kind.
    fn owner_key(&self, model: &Model<'_>, o: OwnerId) -> String {
        match o {
            OwnerId::Scene => model.scenes[self.scene_index].name.to_owned(),
            OwnerId::Actor { group, slot } => {
                let g = &model.groups[group];
                let name = model.kinds[g.kind].name;
                match g.pool {
                    Some(_) => format!("{name}[{}]", first_index(model, group) + slot),
                    None => name.to_owned(),
                }
            }
        }
    }

    /// The traced cells of each map the record lists (06: `maps`, present
    /// when the layout lists any), each its tile kind's index as the map
    /// held it; a cell no tile kind fills, or one outside the map, is left
    /// out.
    fn traced_cells(
        &self,
        shape: &TraceShape,
    ) -> Option<BTreeMap<String, BTreeMap<String, RawValue>>> {
        if shape.cells.is_empty() {
            return None;
        }
        let mut out: BTreeMap<String, BTreeMap<String, RawValue>> = BTreeMap::new();
        for ((name, r, c), cell) in shape.cells.iter().zip(&self.cells) {
            if let Some(Some(k)) = cell {
                out.entry(name.clone())
                    .or_default()
                    .insert(format!("r{r}c{c}"), RawValue::from(*k));
            }
        }
        Some(out)
    }
}

/// The trace index of group `group`'s first slot: the capacities of the
/// earlier groups of its kind, in walk order, summed.
pub(crate) fn first_index(model: &Model<'_>, group: usize) -> usize {
    let kind = model.groups[group].kind;
    model.groups[..group]
        .iter()
        .filter(|g| g.kind == kind)
        .map(|g| g.capacity)
        .sum()
}
