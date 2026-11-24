//! The camera streamer (05 ▸ Camera and streaming, ▸ Spawn points in
//! maps; 04 §7 ▸ Camera): what a scene's map larger than the screen keeps
//! beyond its cells. The geometry is ldh-target's (stream.rs), which the
//! ROM's streamer shares; what is here and in stream_lines.rs is the state
//! and when it changes, which the backend mirrors (rulings ▸ Ninety-ninth
//! round, questions 728 and 729).
//!
//! - **The ring** (stream_lines.rs). A map longer than the hardware map
//!   on an axis is held in it as a ring of 32 lines on that axis, map
//!   column c at hardware column c mod 32, row r at hardware row r mod 32,
//!   from `Profile::ring_start` of the camera: lines 0 to 31 at the
//!   scene's start, drawn by its implicit cut. Each line the ring gains is
//!   due; last in phase 6, before tile streaming, the due lines are
//!   queued in the room the tick's other writes leave, split where it
//!   ends, from the map's cells as they stand then; a line the screen
//!   shows before it has landed is the camera-speed debug check.
//! - **Spawn points.** Each legend spawn is a point, armed, live or spent.
//!   An armed point spawns when its cell enters the activation band, the
//!   screen widened by 2 tiles on each side of each axis the map scrolls
//!   on, as the camera moves: the points in the band at the camera's
//!   start at the scene's start, live in its first tick, as a one-screen
//!   map's are. Its actor is despawned once wholly 4 tiles past an edge of
//!   the screen on an axis the map scrolls on, a kill without `kill` (its
//!   trails abort, `finally` and all), and the point is armed again; a
//!   kill by the game spends it. One that a recycling spawn replaced is
//!   armed again. Points entering together spawn in legend order; a full
//!   pool makes none and leaves the point armed.
//! - **When.** In phase 5 the despawns join the tick's kills, which apply
//!   first; then the points entering spawn, live in the next tick as a
//!   spawn statement's are. The ring's lines are phase 6's. A camera move
//!   in a cut's body has every line it gains written with the body's own
//!   writes, at once; its spawns wait for the next tick's phase 5.
//!
//! A `ram` map larger than the screen with legend spawns, and one past the
//! hardware map that is `ram` (question 80 (4): the streamer drawing a
//! shadow is ruled, not built), `double` or a `cell 16` one with an `edits`
//! log, stop the run as Unsupported.

use ldh_ir::ast::{AssetData, AssetId, MapCells, MapData};
use ldh_target::stream::{CellTiles, Scrolls};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::memory::{OwnerId, World};
use crate::model::Model;
use crate::stream_lines::Ring;
use crate::value::Val;

/// A scene's streamed map: its ring, for a map longer than the hardware
/// map on an axis; the axes it scrolls on; the camera the band was last
/// taken at; and each legend spawn's point, in legend order.
#[derive(Clone, Debug)]
pub struct Stream {
    pub(crate) map: AssetId,
    pub(crate) ring: Option<Ring>,
    scrolls: Scrolls,
    band_at: Option<(i64, i64)>,
    points: Vec<Point>,
}

/// A spawn point's state (05 ▸ Spawn points in maps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Point {
    Armed,
    /// Its actor, by slot and the slot's generation when it was made.
    Live {
        group: usize,
        slot: usize,
        generation: u32,
    },
    Spent,
}

const RING_RAM: &str = "the camera streamer's ring for a `ram` map larger than the hardware's, drawn from its shadow (question 80 (4))";
const POINTS_RAM: &str = "the camera streamer's spawn points in a `ram` map larger than the screen, which it does not stream (question 80 (4))";
const RING_DOUBLE: &str = "the camera streamer's ring for a `double` map";
/// Defense in depth: `Model::new` refuses every `cell 16` `edits` map, so
/// no checked program reaches this branch (its name is the lowering's, at
/// the map's declaration); a caller handing [`ring_needed`] a map directly
/// stops here with the streamer's name.
const RING_EDITS16: &str =
    "the camera streamer's ring for a `cell 16` `edits` map larger than the hardware's";

/// Map `m`'s size in hardware tiles, columns then rows.
pub fn tiles(m: &MapData) -> (u16, u16) {
    let t = usize::from(m.cell / 8).max(1);
    let cols = m.rows.first().map_or(0, Vec::len) * t;
    let rows = m.rows.len() * t;
    // A checked map's literal is far below 65,536 tiles a side.
    (
        u16::try_from(cols).unwrap_or(u16::MAX),
        u16::try_from(rows).unwrap_or(u16::MAX),
    )
}

/// Map `m`'s size in its own cells, columns then rows.
pub fn cells(m: &MapData) -> (u16, u16) {
    (
        u16::try_from(m.rows.first().map_or(0, Vec::len)).unwrap_or(u16::MAX),
        u16::try_from(m.rows.len()).unwrap_or(u16::MAX),
    )
}

/// Whether map `m` is held as a ring: true when it is longer than the
/// hardware map on an axis and the streamer runs it, false when the
/// hardware map holds it whole, and what is not built for one past the
/// hardware map the streamer does not run.
pub fn ring_needed(model: &Model<'_>, m: &MapData) -> Result<bool, &'static str> {
    let p = model.profile();
    let (cols, rows) = tiles(m);
    if cols <= p.maps.width_tiles && rows <= p.maps.height_tiles {
        return Ok(false);
    }
    if m.storage.cells == MapCells::Ram {
        Err(RING_RAM)
    } else if m.storage.double {
        Err(RING_DOUBLE)
    } else if matches!(m.storage.cells, MapCells::Edits(_)) && m.cell != 8 {
        Err(RING_EDITS16)
    } else {
        Ok(true)
    }
}

/// The camera in whole pixels, x then y.
pub(crate) fn camera(world: &World<'_>) -> (i64, i64) {
    match &world.camera {
        // A `px` value's raw form has 8 fraction bits (view.rs).
        Val::Vec2(x, y) => (x.raw() >> 8, y.raw() >> 8),
        _ => (0, 0),
    }
}

/// The map data of the scene's streamed map.
pub(crate) fn data<'m>(model: &Model<'m>, a: AssetId) -> Option<&'m MapData> {
    match &model.typed.assets.get(a.index())?.data {
        AssetData::Map(m) => Some(m),
        _ => None,
    }
}

/// A scene start's map `a`: a map larger than the screen with legend
/// spawns gets its points, those in the band at the camera spawned now,
/// and one longer than the hardware map its ring; any other map's spawns
/// are legend.rs's, all at once.
pub fn start<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
    a: AssetId,
    m: &'a MapData,
    at: &str,
) -> R<()> {
    let p = model.profile();
    let (cols, rows) = tiles(m);
    let scrolls = p.scrolls(cols, rows);
    let ring = ring_needed(model, m);
    let cell = CellTiles::new(u16::from(m.cell));
    let size = cells(m);
    world.stream = None;
    let stream = |ring: bool, points| Stream {
        map: a,
        ring: ring.then(|| Ring::new(size, cell)),
        scrolls,
        band_at: None,
        points,
    };
    if !(scrolls.x || scrolls.y) || m.spawns.is_empty() {
        if ring == Ok(true) {
            world.stream = Some(stream(true, Vec::new()));
        }
        return crate::legend::legend_spawns(model, world, m, at);
    }
    if m.storage.cells == MapCells::Ram {
        return Err(Unsupported::new(POINTS_RAM, at).into());
    }
    let ring = ring.map_err(|what| Unsupported::new(what, at))?;
    world.stream = Some(stream(ring, vec![Point::Armed; m.spawns.len()]));
    spawn_entering(model, world)
}

/// Phase 5, before the kills apply: each live point's actor wholly 4
/// tiles past an edge of the screen on an axis the map scrolls on is
/// marked killed, its point armed; one a recycling spawn replaced has its
/// point armed.
pub fn despawn(model: &Model<'_>, world: &mut World<'_>) {
    let cam = camera(world);
    let p = model.profile();
    let World { stream, groups, .. } = world;
    let Some(st) = stream.as_mut() else {
        return;
    };
    for point in &mut st.points {
        let Point::Live {
            group,
            slot,
            generation,
        } = *point
        else {
            continue;
        };
        let g = &mut groups[group];
        let actor = g.slots[slot]
            .as_mut()
            .filter(|_| g.generations[slot] == generation);
        let Some(actor) = actor else {
            *point = Point::Armed;
            continue;
        };
        if actor.killed {
            continue;
        }
        let def = &model.kinds[model.groups[group].kind];
        let at = match def.field("pos").map(|i| &actor.state.fields[i]) {
            Some(Val::Vec2(x, y)) => (x.raw() >> 8, y.raw() >> 8),
            _ => continue,
        };
        if p.despawns(st.scrolls, cam, at, def.size) {
            actor.killed = true;
            *point = Point::Armed;
        }
    }
}

/// Phase 5, as a killed actor in slot `s` of group `g` is freed: a point
/// whose actor it is was killed by the game, and is spent.
pub fn freed(world: &mut World<'_>, g: usize, s: usize) {
    let generation = world.groups[g].generations[s];
    let Some(st) = world.stream.as_mut() else {
        return;
    };
    let live = Point::Live {
        group: g,
        slot: s,
        generation,
    };
    for p in st.points.iter_mut().filter(|p| **p == live) {
        *p = Point::Spent;
    }
}

/// Phase 5, after the kills: the points entering the band spawn. The
/// ring's lines wait for phase 6 (stream_lines.rs ▸ catch_up).
pub fn advance<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    spawn_entering(model, world)
}

/// Each armed point whose cell is in the band now and was not at the last
/// camera the band was taken at (none, at the scene's start) spawns, in
/// legend order.
fn spawn_entering<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let cam = camera(world);
    let Some(st) = world.stream.as_mut() else {
        return Ok(());
    };
    let (a, prev) = (st.map, st.band_at.replace(cam));
    let Some(m) = data(model, a) else {
        return Ok(());
    };
    let p = model.profile();
    let size = i64::from(m.cell);
    let entering: Vec<usize> = (0..st.points.len())
        .filter(|&i| {
            let s = &m.spawns[i];
            let at = (i64::from(s.col) * size, i64::from(s.row) * size);
            let band = |c| p.in_band(st.scrolls, c, at, (size, size));
            st.points[i] == Point::Armed && band(cam) && !prev.is_some_and(band)
        })
        .collect();
    if entering.is_empty() {
        return Ok(());
    }
    let name = model.typed.assets[a.index()].name.as_str();
    let mut exec = Exec {
        model,
        world,
        owner: OwnerId::Scene,
        label: None,
        running: crate::exec::Running::Trail,
        tear: crate::trail::Opted::default(),
    };
    for i in entering {
        let Some(OwnerId::Actor { group, slot }) = exec.legend_spawn(&m.spawns[i], m.cell, name)?
        else {
            continue;
        };
        let generation = exec.world.groups[group].generations[slot];
        if let Some(st) = exec.world.stream.as_mut() {
            st.points[i] = Point::Live {
                group,
                slot,
                generation,
            };
        }
    }
    Ok(())
}
