//! The camera streamer's ring (05 ▸ Camera and streaming; rulings ▸
//! Ninety-ninth round, questions 728 and 729 (b); Revision 1368): the map
//! cell lines a scene's map longer than the hardware map holds there, and
//! the schedule that draws the lines a camera move brings in. The ROM's
//! streamer (ldh-gb stream.asm) keeps the same state and runs the same
//! schedule; the geometry is ldh-target's stream.rs.
//!
//! - **The ring.** On each axis the map is longer than the hardware map
//!   along, the ring holds its 32 tile lines, a whole number of the map's
//!   cells: 32 cells for a `cell 8` map, 16 for a `cell 16` one, from
//!   `Profile::ring_start` of the camera: the cell holding five tiles
//!   behind the camera's first, the rest ahead. On an axis the hardware
//!   map holds the map whole, every line, at its own index.
//! - **Due lines.** Last in phase 6 the ring follows the camera: the lines
//!   it gives up stop being due, and those it gains join the due list in
//!   the order the camera meets them (`Profile::ring_gains`), columns
//!   before rows. Each due line remembers the first map cell along it
//!   still to draw.
//! - **Catching up within B.** Then, before tile streaming, the due lines
//!   are queued front first, each from that cell to the end of the ring
//!   across, as many as the room the tick's other writes leave holds
//!   (B less the backlog, the tick's entries and its header, as tile
//!   streaming takes it), the last split where the room ends
//!   (`Profile::line_fit`). A `cell 16` cell's each hardware row is a
//!   two-byte entry, so a column is 2-byte entries and a row runs of
//!   them. Cells are read from the map's data patched by its edit log as
//!   they stand when queued. A line queued whole leaves the due list and
//!   waits for its group to land.
//! - **The camera-speed check.** After the drain, a line the screen shows
//!   that is still due, or queued in a group not landed, stops the run
//!   (`DebugCheck::CameraTooFast`; 04 §7 ▸ Camera), in due order. The
//!   landing list is always empty by then (review rv145 N1): the lines are
//!   queued only in the room the tick's drain has, so the drain lands
//!   them all, and a display-off tick's queue lands whole. It stays here as
//!   a guard on that arithmetic; the ROM's streamer keeps no landing list
//!   and makes no camera-speed check (05 Revision 586, patterns.md
//!   Errata 76), like the ROM's other debug checks.
//!
//! A display-off tick (tick 0, a `goto`'s, a cut's armed tick) and a cut's
//! body queue every due line whole, since everything queued then lands.

use std::collections::VecDeque;
use std::ops::Range;

use ldh_target::Profile;
use ldh_target::stream::{Axis, CellTiles};

use crate::error::DebugCheck;
use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;
use crate::screen::Cell;
use crate::stream::{camera, data};

/// A streamed map's ring: where it starts on each axis, the map's size,
/// the lines still to queue and those queued in a group not yet landed.
#[derive(Clone, Debug)]
pub struct Ring {
    /// The first map cell column and row it holds; 0 on an axis the
    /// hardware map holds the map whole along.
    start: (u16, u16),
    /// The map's columns and rows, in cells.
    size: (u16, u16),
    /// The map's cell side in hardware tiles.
    cell: CellTiles,
    due: VecDeque<Line>,
    landing: Vec<(Axis, u16, u64)>,
}

/// A due line: map cell column (axis x) or row (axis y) `index`, queued up
/// to map cell `next` along it, its last part so far in group `queued`.
#[derive(Clone, Copy, Debug)]
struct Line {
    axis: Axis,
    index: u16,
    next: u16,
    queued: Option<u64>,
}

fn on(axis: Axis, v: (u16, u16)) -> u16 {
    match axis {
        Axis::X => v.0,
        Axis::Y => v.1,
    }
}

fn across(axis: Axis) -> Axis {
    match axis {
        Axis::X => Axis::Y,
        Axis::Y => Axis::X,
    }
}

impl Ring {
    /// The ring of a `size` map at the scene's start: lines 0 to the ring's
    /// length on each ringed axis, which the scene start's cut draws.
    pub fn new(size: (u16, u16), cell: CellTiles) -> Self {
        Ring {
            start: (0, 0),
            size,
            cell,
            due: VecDeque::new(),
            landing: Vec::new(),
        }
    }

    /// The map cell lines on `axis` the ring holds.
    fn held(&self, p: &Profile, axis: Axis) -> Range<u16> {
        let len = on(axis, self.size);
        if !p.ringed(axis, len * self.cell.count()) {
            return 0..len;
        }
        let s = on(axis, self.start);
        s..s + p.ring_cells(axis, self.cell)
    }

    /// The ring follows the camera `cam`: on each ringed axis, the lines
    /// it gives up stop being due and those it gains are due, in the
    /// order the camera meets them, columns before rows.
    fn follow(&mut self, p: &Profile, cam: (i64, i64)) {
        for (axis, c) in [(Axis::X, cam.0), (Axis::Y, cam.1)] {
            let len = on(axis, self.size);
            if !p.ringed(axis, len * self.cell.count()) {
                continue;
            }
            let (from, to) = (on(axis, self.start), p.ring_start(axis, c, len, self.cell));
            if from == to {
                continue;
            }
            match axis {
                Axis::X => self.start.0 = to,
                Axis::Y => self.start.1 = to,
            }
            let held = self.held(p, axis);
            self.due
                .retain(|l| l.axis != axis || held.contains(&l.index));
            self.landing
                .retain(|&(a, i, _)| a != axis || held.contains(&i));
            for index in p.ring_gains(axis, from, to, self.cell) {
                self.due.push_back(Line {
                    axis,
                    index,
                    next: 0,
                    queued: None,
                });
            }
        }
    }

    /// The map cell lines of due line `l` still to draw: from its next cell
    /// to the end of what the ring holds across it.
    fn rest(&self, p: &Profile, l: Line) -> Range<u16> {
        let held = self.held(p, across(l.axis));
        l.next.max(held.start)..held.end
    }

    /// The hardware cell map cell (`cx`, `cy`) is drawn at while the ring
    /// holds it; None while it does not.
    fn cell(&self, p: &Profile, cx: u16, cy: u16) -> Option<(u16, u16)> {
        let t = self.cell.count();
        let at = |axis: Axis, v: u16| {
            let held = self.held(p, axis);
            held.contains(&v).then_some((v * t) % p.ring_len(axis))
        };
        Some((at(Axis::X, cx)?, at(Axis::Y, cy)?))
    }
}

/// Phase 6, last before tile streaming, or a cut's body (`unbudgeted`,
/// as a display-off tick's): the ring follows the camera and its due
/// lines are queued in the room the tick leaves, the last split where it
/// ends.
pub fn catch_up(model: &Model<'_>, world: &mut World<'_>, unbudgeted: bool) {
    let cam = camera(world);
    let p = model.profile();
    let Some(st) = world.stream.as_mut() else {
        return;
    };
    let a = st.map;
    let Some(m) = data(model, a) else {
        return;
    };
    let Some(mut ring) = st.ring.take() else {
        return;
    };
    let cell = ring.cell;
    ring.follow(p, cam);
    let b = &p.write_budget;
    let mut room = if unbudgeted {
        u32::MAX
    } else {
        b.budget
            .saturating_sub(world.queue.charged() + b.group_header)
    };
    let grid = world.grid(a, m);
    let kind = |c: u16, r: u16| {
        let k = grid
            .get(usize::from(r))
            .and_then(|row| row.get(usize::from(c)))
            .copied()
            .flatten()
            // No checked program has a cell without a kind (MapData).
            .unwrap_or(0);
        Cell::Tile {
            tiles: m.tileset,
            kind: k,
            cell16: cell.count() == 2,
            col: 0,
            row: 0,
        }
    };
    let group = world.queue.open_group();
    let mut writes: Vec<(Axis, ldh_target::Write, Vec<Cell>)> = Vec::new();
    while let Some(&l) = ring.due.front() {
        let rest = ring.rest(p, l);
        let n = if unbudgeted {
            rest.len() as u16
        } else {
            p.line_fit(l.axis, l.index, rest.clone(), room, cell)
        };
        let queued = if n > 0 { Some(group) } else { l.queued };
        for w in p.line_writes(l.axis, l.index, rest.start..rest.start + n, cell) {
            room = room.saturating_sub(w.charge(b.entry));
            let cells: Vec<Cell> = (0..w.cells)
                .flat_map(|k| {
                    let (cx, cy) = match l.axis {
                        Axis::X => (l.index, w.cell + k),
                        Axis::Y => (w.cell + k, l.index),
                    };
                    let Cell::Tile { tiles, kind, .. } = kind(cx, cy) else {
                        unreachable!("kind gives a map tile")
                    };
                    (0..cell.count()).map(move |col| Cell::Tile {
                        tiles,
                        kind,
                        cell16: cell.count() == 2,
                        col: col as u8,
                        row: w.row,
                    })
                })
                .collect();
            writes.push((l.axis, w.write, cells));
        }
        if rest.start + n < rest.end {
            if let Some(front) = ring.due.front_mut() {
                front.next = rest.start + n;
                front.queued = queued;
            }
            break;
        }
        ring.due.pop_front();
        // A line whose cells all left the ring across before its turn
        // came has nothing left to land.
        if let Some(g) = queued {
            ring.landing.push((l.axis, l.index, g));
        }
    }
    let allow = model.typed.scenes[world.scene_index].allow_tear;
    for (axis, w, cells) in writes {
        let how = Append {
            allow_tear: allow,
            flushed: unbudgeted,
            // A `cell 8` column's cells are records of their own layout on
            // the ROM (stream.asm ▸ ColumnRec), a row's runs entries; a
            // `cell 16` column's cells are two-byte entries (`QAppendPair`).
            column: axis == Axis::X && cell.count() == 1,
            fill: false,
        };
        world
            .queue
            .write(b, w, how, Some(&cells), &mut world.screen);
    }
    if let Some(st) = world.stream.as_mut() {
        st.ring = Some(ring);
    }
}

/// After phase 6's drain: the lines whose group landed leave the ring's
/// landing list, and a line the screen shows that has not landed is the
/// camera-speed check (04 §7 ▸ Camera; question 729 (b)).
pub fn check_landed(model: &Model<'_>, world: &mut World<'_>) -> Result<(), DebugCheck> {
    let cam = camera(world);
    let p = model.profile();
    // A screen faded blank shows no line (screen.rs ▸ shown; review rv145
    // F1), so a teleport behind a fade is not caught early.
    let blank = world.screen.shift >= 3;
    let World { stream, queue, .. } = world;
    let Some(ring) = stream.as_mut().and_then(|s| s.ring.as_mut()) else {
        return Ok(());
    };
    ring.landing.retain(|&(_, _, g)| !queue.landed(g));
    if blank {
        return Ok(());
    }
    let t = ring.cell.count();
    let shown = |axis: Axis| {
        let c = match axis {
            Axis::X => cam.0,
            Axis::Y => cam.1,
        };
        p.shown_lines(axis, c, on(axis, ring.size) * t)
    };
    let late = ring
        .due
        .iter()
        .map(|l| (l.axis, l.index))
        .chain(ring.landing.iter().map(|&(a, i, _)| (a, i)))
        .find(|&(axis, i)| {
            let shown = shown(axis);
            (0..t).any(|j| shown.contains(&(i * t + j)))
        });
    match late {
        Some((axis, line)) => Err(DebugCheck::CameraTooFast { axis, line }),
        None => Ok(()),
    }
}

/// The hardware cell a `settile` on ring-held map `a` writes map cell
/// (`cx`, `cy`) at: its ring cell while the scene shows `a` and its ring
/// holds the cell; None when nothing is queued, the log covering the cell
/// until its line comes into the ring.
pub fn ring_cell(
    model: &Model<'_>,
    world: &World<'_>,
    a: ldh_ir::ast::AssetId,
    cx: u16,
    cy: u16,
) -> Option<(u16, u16)> {
    let st = world.stream.as_ref().filter(|st| st.map == a)?;
    st.ring.as_ref()?.cell(model.profile(), cx, cy)
}
