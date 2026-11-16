//! The camera streamer (05 ▸ Camera and streaming, ▸ Spawn points in
//! maps; 04 §7 ▸ Camera): what a scene's map wider than the screen keeps
//! beyond its cells. The geometry is ldh-target's (stream.rs), which the
//! ROM's streamer shares; what is here is the state and when it changes,
//! which the backend mirrors (05 Revision 563, applied provisionally).
//!
//! - **The ring.** A map wider than the hardware map is held in it as a
//!   ring of 32 columns, map column c at hardware column c mod 32, from
//!   `Profile::ring_start` of the camera: columns 0 to 31 at the scene's
//!   start, drawn by its implicit cut. Each column the ring gains is
//!   written whole, from the map's data patched by its `edits` log, one
//!   one-byte entry a row top to bottom, in the tick's group, charged
//!   against B like any entry: a move that gains more than fits tears.
//! - **Spawn points.** Each legend spawn is a point, armed, live or spent.
//!   An armed point spawns when its cell enters the activation band, the
//!   screen widened by 2 tiles on each side, as the camera moves: the
//!   points in the band at camera 0 at the scene's start, live in its
//!   first tick, as a one-screen map's are. Its actor is despawned once
//!   wholly 4 tiles behind the screen's left edge, a kill without `kill`
//!   (its trails abort, `finally` and all), and the point is armed again;
//!   a kill by the game spends it. One that a recycling spawn replaced is
//!   armed again. Points entering together spawn in legend order; a full
//!   pool makes none and leaves the point armed.
//! - **When.** In phase 5: the despawns join the tick's kills, which apply
//!   first; then the points entering spawn, live in the next tick as a
//!   spawn statement's are; then the ring's columns are queued. A camera
//!   move in a cut's body has the ring's columns written with the body's
//!   own writes, at once; its spawns wait for the next tick's phase 5.
//!
//! A map taller than the screen with legend spawns, a `ram` map wider
//! than the screen with them, and one past the hardware map that is `ram`
//! (question 80 (4): the streamer drawing a shadow is ruled, not built),
//! `double`, `cell 16`, taller than the hardware map or with a column over
//! B, stop the run as Unsupported (questions 728 and 729).

use ldh_ir::ast::{AssetData, AssetId, MapCells, MapData};

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::memory::{OwnerId, World};
use crate::model::Model;
use crate::screen::Cell;
use crate::value::Val;

/// A scene's streamed map: its ring's first column, for a map wider than
/// the hardware map; the camera x the band was last taken at; and each
/// legend spawn's point, in legend order.
#[derive(Clone, Debug)]
pub struct Stream {
    map: AssetId,
    ring: Option<u16>,
    band_at: Option<i64>,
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

const RING_RAM: &str = "the camera streamer's ring for a `ram` map wider than the hardware's, drawn from its shadow (question 80 (4))";
const POINTS_RAM: &str = "the camera streamer's spawn points in a `ram` map wider than the screen, which it does not stream (question 80 (4))";
const RING_DOUBLE: &str = "the camera streamer's ring for a `double` map";
const RING_CELL16: &str = "the camera streamer's ring for a `cell 16` map";
const RING_ROWS: &str =
    "the camera streamer's rows, for a map taller than the hardware's (question 728)";
const RING_SPLIT: &str = "the camera streamer's column split over two frames, for a map whose column does not fit the write budget (question 729)";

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

/// Whether map `m` is held as a ring: true when it is wider than the
/// hardware map and the streamer runs it, false when the hardware map
/// holds it whole, and what is not built for one past the hardware map
/// the streamer does not run.
pub fn ring_needed(model: &Model<'_>, m: &MapData) -> Result<bool, &'static str> {
    let p = model.profile();
    let (cols, rows) = tiles(m);
    if cols <= p.maps.width_tiles && rows <= p.maps.height_tiles {
        return Ok(false);
    }
    let b = &p.write_budget;
    let column = u32::from(rows) * (1 + b.entry) + b.group_header;
    if m.storage.cells == MapCells::Ram {
        Err(RING_RAM)
    } else if m.storage.double {
        Err(RING_DOUBLE)
    } else if m.cell != 8 {
        Err(RING_CELL16)
    } else if rows > p.maps.height_tiles {
        Err(RING_ROWS)
    } else if column > b.budget {
        Err(RING_SPLIT)
    } else {
        Ok(true)
    }
}

/// The camera's x in whole pixels.
fn camera_x(world: &World<'_>) -> i64 {
    match &world.camera {
        // A `px` value's raw form has 8 fraction bits (view.rs).
        Val::Vec2(x, _) => x.raw() >> 8,
        _ => 0,
    }
}

/// The map data of the scene's streamed map.
fn data<'m>(model: &Model<'m>, a: AssetId) -> Option<&'m MapData> {
    match &model.typed.assets.get(a.index())?.data {
        AssetData::Map(m) => Some(m),
        _ => None,
    }
}

/// A scene start's map `a`: a map wider than the screen with legend
/// spawns gets its points, those in the band at camera 0 spawned now, and
/// one wider than the hardware map its ring; any other map's spawns are
/// legend.rs's, all at once.
pub fn start<'a>(
    model: &Model<'a>,
    world: &mut World<'a>,
    a: AssetId,
    m: &'a MapData,
    at: &str,
) -> R<()> {
    let p = model.profile();
    let (cols, rows) = tiles(m);
    let wide = cols > p.screen.width_tiles;
    let ring = ring_needed(model, m);
    world.stream = None;
    if !wide || m.spawns.is_empty() {
        if ring == Ok(true) {
            world.stream = Some(Stream {
                map: a,
                ring: Some(0),
                band_at: None,
                points: Vec::new(),
            });
        }
        return crate::legend::legend_spawns(model, world, m, at);
    }
    if rows > p.screen.height_tiles {
        return Err(Unsupported::new(crate::legend::STREAMED_SPAWNS, at).into());
    }
    if m.storage.cells == MapCells::Ram {
        return Err(Unsupported::new(POINTS_RAM, at).into());
    }
    let ring = ring.map_err(|what| Unsupported::new(what, at))?;
    world.stream = Some(Stream {
        map: a,
        ring: ring.then_some(0),
        band_at: None,
        points: vec![Point::Armed; m.spawns.len()],
    });
    spawn_entering(model, world)
}

/// Phase 5, before the kills apply: each live point's actor wholly 4
/// tiles behind the screen's left edge is marked killed, its point armed;
/// one a recycling spawn replaced has its point armed.
pub fn despawn(model: &Model<'_>, world: &mut World<'_>) {
    let cam = camera_x(world);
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
        let x = match def.field("pos").map(|i| &actor.state.fields[i]) {
            Some(Val::Vec2(x, _)) => x.raw() >> 8,
            _ => continue,
        };
        if p.behind(cam, x + def.size.0) {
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

/// Phase 5, after the kills: the points entering the band spawn, then the
/// ring's columns are queued.
pub fn advance<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    spawn_entering(model, world)?;
    columns(model, world);
    Ok(())
}

/// Each armed point whose cell is in the band now and was not at the last
/// camera x the band was taken at (none, at the scene's start) spawns, in
/// legend order.
fn spawn_entering<'a>(model: &Model<'a>, world: &mut World<'a>) -> R<()> {
    let cam = camera_x(world);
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
            let x = i64::from(m.spawns[i].col) * size;
            st.points[i] == Point::Armed
                && p.in_band(cam, x, size)
                && !prev.is_some_and(|b| p.in_band(b, x, size))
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

/// The columns the ring gains since the camera last moved it, each queued
/// whole, left to right, from the map's cells as they stand.
pub fn columns(model: &Model<'_>, world: &mut World<'_>) {
    let cam = camera_x(world);
    let Some(st) = world.stream.as_mut() else {
        return;
    };
    let (Some(from), Some(m)) = (st.ring, data(model, st.map)) else {
        return;
    };
    let p = model.profile();
    let (cols, rows) = tiles(m);
    let to = p.ring_start(cam, cols);
    if to == from {
        return;
    }
    st.ring = Some(to);
    let a = st.map;
    let grid = world.grid(a, m);
    let mut writes = Vec::new();
    for col in p.ring_gains(from, to) {
        for (r, w) in p.column_writes(col, rows).into_iter().enumerate() {
            let kind = grid
                .get(r)
                .and_then(|row| row.get(usize::from(col)))
                .copied()
                .flatten()
                // No checked program has a cell without a kind (MapData).
                .unwrap_or(0);
            let cell = Cell::Tile {
                tiles: m.tileset,
                kind,
                cell16: false,
                col: 0,
                row: 0,
            };
            writes.push((w, cell));
        }
    }
    let allow = model.typed.scenes[world.scene_index].allow_tear;
    let b = &p.write_budget;
    for (w, cell) in writes {
        world.queue.write(b, w, allow, Some(&[cell]));
    }
}

/// The hardware column a `settile` on ring-held map `a` writes map tile
/// column `col` at: its ring column while the scene shows `a` and its ring
/// holds the column; None when nothing is queued, the log covering the
/// cell until its column comes into the ring, and a map the scene does not
/// show queuing nothing (question 80 (3)).
pub fn ring_column(world: &World<'_>, a: AssetId, col: u16, width: u16) -> Option<u16> {
    let st = world.stream.as_ref().filter(|st| st.map == a)?;
    let from = st.ring?;
    (from..from.saturating_add(width))
        .contains(&col)
        .then_some(col % width)
}
