//! Canvases (04 §7 ▸ Canvases, Revision 1543; rulings ▸ Hundred-twenty-
//! eighth round 1; 06 ▸ Memory layout ▸ Canvases): each canvas's buffer,
//! laid out as ldh-ir's `canvas` module lays it for both executors, its
//! dirty marks and its trickle cursor.
//!
//! - **Drawing** sets pixels in the buffer at once, clipped silently at
//!   the canvas's edges, and marks dirty each tile whose bytes it changed
//!   (04: "each tile it changes"), so drawing a pixel its own ink again
//!   queues nothing. An ink past 3 stops the run (`canvas_ink`).
//! - **Reading** is strict: `ink_at` and `extent` outside the canvas stop
//!   the run as a bounds check, as `tile_at` does, and so does an
//!   `extent` step other than 1 or −1 (`canvas_step`).
//! - **The trickle**, in phase 6 after the camera streamer's lines and
//!   before the seamless stream set (view.rs), walks the canvases the
//!   scene names in declaration order, each queuing its dirty tiles in
//!   tile order from the tile after the last it queued, wrapping, each a
//!   16-byte entry of tile data, as many as fit the room the tick's group
//!   leaves (B less the header, the group's entries so far and the
//!   entries still waiting from earlier ticks, as the seamless stream set
//!   takes it: change.rs; review rv263 F1), and clears their marks. A tick
//!   drained with the display off (a plain start's first tick) has no
//!   budget, so every dirty tile goes.
//! - **A cut's body** ends with every dirty tile of the scene's canvases
//!   copied with the display off (cut.rs).
//! - **A scene start** puts its own canvases (not `saved`, named by it
//!   alone, no handle to them flowing: ldh-ir canvas.rs; review rv264 F1)
//!   back to ink 0, and marks every tile of each canvas it names dirty,
//!   so `pending` reads true in the start. The tick whose phase 5
//!   started it trickles none of them (`World::canvas_held`): they first
//!   trickle in the scene's first tick, whole behind a plain start's
//!   implicit cut, and in the room each tick leaves behind a `seamless`
//!   start's map draw (04 §7 ▸ Canvases, Revision 1624; review rv263 F2).
//!
//! The interpreter's screen keeps no canvas pixels: a `blit` lands cells
//! naming the canvas's tiles, and the trickle's entries land no cell.

use ldh_ir::ast::{AssetData, AssetId, CanvasOp, Program, SceneId};
use ldh_ir::canvas::{Canvas, TILE_BYTES};
use ldh_ir::lir::{ArtObject, StampObject, bake_frame};
use ldh_ir::{CanvasRecord, RawValue};
use ldh_tables::{Scalar, Value};
use ldh_target::Write;

use crate::error::{DebugCheck, R, Unsupported};
use crate::exec::Exec;
use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;
use crate::value::{MISTYPED, Val};

/// What `stamp` stops as when the run was handed no sheet for its sprite
/// (`Placement::sheets`: the host converts the art when the program
/// stamps, so only a host that did not, a test's, meets this).
const STAMP_NO_SHEET: &str = "`stamp` of a sprite the run was handed no art for (Placement::sheets; ldh run, trace and test convert it)";

/// What `stamp` stops as for a parted sprite, whose look changes at run
/// time where the cartridge's table holds its power-on look.
const STAMP_PARTED: &str = "`stamp` of a parted sprite (its look changes at run time)";

/// The program's canvases and where each is named.
#[derive(Clone, Debug, Default)]
pub struct Canvases {
    /// In declaration order.
    pub list: Vec<Canvas>,
    /// Each canvas's name, as `list` orders them.
    pub names: Vec<String>,
    /// Each asset's place in `list`, by asset index.
    by_asset: Vec<Option<usize>>,
    /// Each scene's named canvases, places in `list` in declaration order.
    by_scene: Vec<Vec<usize>>,
}

impl Canvases {
    pub fn of(p: &Program) -> Canvases {
        let set = ldh_ir::canvas::canvases(p);
        let mut by_asset = vec![None; p.assets.len()];
        for (i, c) in set.list.iter().enumerate() {
            by_asset[c.asset.index()] = Some(i);
        }
        let by_scene = (0..p.scenes.len())
            .map(|s| {
                let s = SceneId(s as u32);
                (0..set.list.len())
                    .filter(|&i| set.naming.names(s, set.list[i].asset))
                    .collect()
            })
            .collect();
        let names = set
            .list
            .iter()
            .map(|c| p.assets[c.asset.index()].name.clone())
            .collect();
        Canvases {
            list: set.list,
            names,
            by_asset,
            by_scene,
        }
    }

    /// The place of canvas asset `a` in the list.
    pub fn place(&self, a: AssetId) -> Option<usize> {
        self.by_asset.get(a.index()).copied().flatten()
    }
}

/// One canvas's state: its buffer, a dirty mark a tile, and the tile the
/// trickle looks at first.
#[derive(Clone, Debug, Default)]
pub struct Pixels {
    pub buf: Vec<u8>,
    pub dirty: Vec<bool>,
    pub cursor: u16,
}

impl Pixels {
    /// A canvas at ink 0 with nothing dirty.
    pub fn blank(c: &Canvas) -> Pixels {
        Pixels {
            buf: vec![0; c.bytes()],
            dirty: vec![false; usize::from(c.tiles())],
            cursor: 0,
        }
    }

    /// The trace's record of it.
    pub fn record(&self) -> CanvasRecord {
        CanvasRecord {
            dirty: self.dirty.iter().filter(|d| **d).count() as u16,
            sum: ldh_ir::canvas::sum(&self.buf),
        }
    }

    /// Every tile dirty (a scene start, a restore).
    pub fn mark_all(&mut self) {
        self.dirty.fill(true);
    }

    /// Pixel (`x`, `y`) set to `ink`, marking its tile when a byte
    /// changes; nothing outside the canvas.
    fn set(&mut self, c: &Canvas, x: u16, y: u16, ink: u8) {
        let Some((at, mask)) = c.pixel_at(x, y) else {
            return;
        };
        let mut changed = false;
        for (plane, bit) in [(0, 1), (1, 2)] {
            let old = self.buf[at + plane];
            let new = if ink & bit != 0 {
                old | mask
            } else {
                old & !mask
            };
            changed |= new != old;
            self.buf[at + plane] = new;
        }
        if changed {
            self.dirty[at / TILE_BYTES] = true;
        }
    }

    /// Every pixel set to `ink`.
    fn fill(&mut self, ink: u8) {
        let lo = if ink & 1 != 0 { 0xFF } else { 0 };
        let hi = if ink & 2 != 0 { 0xFF } else { 0 };
        for (t, tile) in self.buf.chunks_mut(TILE_BYTES).enumerate() {
            let mut changed = false;
            for (i, b) in tile.iter_mut().enumerate() {
                let new = if i % 2 == 0 { lo } else { hi };
                changed |= *b != new;
                *b = new;
            }
            if changed {
                self.dirty[t] = true;
            }
        }
    }

    /// The ink of pixel (`x`, `y`), which is inside the canvas.
    fn ink(&self, c: &Canvas, x: u16, y: u16) -> u8 {
        let Some((at, mask)) = c.pixel_at(x, y) else {
            return 0;
        };
        u8::from(self.buf[at] & mask != 0) | (u8::from(self.buf[at + 1] & mask != 0) << 1)
    }
}

/// The program's canvases at power-on: every pixel ink 0.
pub fn power_on(model: &Model<'_>) -> Vec<Pixels> {
    model.canvases.list.iter().map(Pixels::blank).collect()
}

/// A scene start: its own canvases back to ink 0, and every tile of each
/// canvas it names dirty.
pub fn scene_start(model: &Model<'_>, world: &mut World<'_>, scene: usize) {
    let cs = &model.canvases;
    for (i, c) in cs.list.iter().enumerate() {
        if c.scene.is_some_and(|s| s.index() == scene) {
            world.canvases[i] = Pixels::blank(c);
        }
    }
    for &i in cs.by_scene.get(scene).into_iter().flatten() {
        world.canvases[i].mark_all();
    }
}

/// The trace's `canvases`, in a program that declares one.
pub fn traced(model: &Model<'_>, records: &[CanvasRecord]) -> Option<Vec<(String, CanvasRecord)>> {
    (!model.canvases.list.is_empty()).then(|| {
        (model.canvases.names.iter().cloned())
            .zip(records.iter().copied())
            .collect()
    })
}

/// Phase 6's trickle: the scene's canvases' dirty tiles in the room the
/// tick's group leaves, or all of them in a tick drained with the display
/// off; nothing in the tick whose phase 5 started the scene.
pub fn trickle(model: &Model<'_>, world: &mut World<'_>) {
    if std::mem::take(&mut world.canvas_held) {
        return;
    }
    queue_dirty(model, world, world.flushed());
}

/// A cut body's end: every dirty tile of the scene's canvases, queued in
/// the body's display-off flush.
pub fn cut_end(model: &Model<'_>, world: &mut World<'_>) {
    queue_dirty(model, world, true);
}

fn queue_dirty(model: &Model<'_>, world: &mut World<'_>, unbounded: bool) {
    let cs = &model.canvases;
    let Some(named) = cs.by_scene.get(world.scene_index) else {
        return;
    };
    let p = model.profile();
    let b = &p.write_budget;
    let entry = u32::from(p.vram.tile_bytes) + b.entry;
    let mut first_slot = 0u16;
    for &i in named {
        let c = &cs.list[i];
        let tiles = c.tiles();
        let how = Append {
            flushed: unbounded,
            ..Append::default()
        };
        let mut t = world.canvases[i].cursor;
        for _ in 0..tiles {
            if world.canvases[i].dirty[usize::from(t)] {
                if !unbounded {
                    // Entries still waiting from earlier ticks count, as the
                    // seamless stream set's do, so the trickle never opens a
                    // group the drain stops inside (review rv263 F1).
                    let left = b
                        .budget
                        .saturating_sub(b.group_header)
                        .saturating_sub(world.queue.charged());
                    if left < entry {
                        return;
                    }
                }
                world.canvases[i].dirty[usize::from(t)] = false;
                world.canvases[i].cursor = (t + 1) % tiles;
                // Which slots the canvas owns is the placement's; tile data
                // is 16-aligned and never split, so any slot shapes alike.
                let slot = (first_slot + t) % p.vram.tiles;
                if let Some(address) = p.vram.tile_address(slot) {
                    let w = Write {
                        address,
                        length: p.vram.tile_bytes,
                    };
                    world.queue.write(b, w, how, None, &mut world.screen);
                }
            }
            t = (t + 1) % tiles;
        }
        first_slot = first_slot.wrapping_add(tiles);
    }
}

impl Exec<'_, '_> {
    /// The canvas a handle names: its place in the model's list.
    fn canvas_place(&self, v: &Val, at: &str) -> R<usize> {
        match v {
            Val::Asset(a) => self.model.canvases.place(*a),
            _ => None,
        }
        .ok_or_else(|| Unsupported::new(MISTYPED, at).into())
    }

    /// A canvas built-in or field, its arguments' values in `vals`, the
    /// canvas first: the drawing ones' value is `()`.
    pub(crate) fn canvas_op(&mut self, op: CanvasOp, vals: &[Val], at: &str) -> R<Val> {
        let Some((handle, args)) = vals.split_first() else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        let i = self.canvas_place(handle, at)?;
        let c = self.model.canvases.list[i];
        let sprite = (op == CanvasOp::Stamp).then(|| args.first()).flatten();
        let mut ints = Vec::with_capacity(args.len());
        for (k, a) in args.iter().enumerate() {
            // `stamp`'s sprite is a handle, not a number.
            if op == CanvasOp::Stamp && k == 0 {
                continue;
            }
            ints.push(a.int(at)?);
        }
        let ink = |v: i64| -> R<u8> {
            u8::try_from(v)
                .ok()
                .filter(|&k| k <= 3)
                .ok_or_else(|| DebugCheck::CanvasInk { ink: v }.into())
        };
        let px = |v: i64| u16::try_from(v).unwrap_or(u16::MAX);
        if let (CanvasOp::Stamp, Some(sprite), &[frame, x, y]) = (op, sprite, ints.as_slice()) {
            let objects = self.stamp_objects(sprite, frame, at)?;
            let pixels = &mut self.world.canvases[i];
            for o in &objects {
                for (r, row) in o.rows.chunks(2).enumerate() {
                    let py = px(y + i64::from(o.dy) + r as i64);
                    for bit in 0..8u16 {
                        let ink = ((row[1] >> (7 - bit)) & 1) << 1 | ((row[0] >> (7 - bit)) & 1);
                        if ink != 0 {
                            pixels.set(&c, px(x + i64::from(o.dx)) + bit, py, ink);
                        }
                    }
                }
            }
            return Ok(Val::Unit);
        }
        let pixels = &mut self.world.canvases[i];
        match (op, ints.as_slice()) {
            (CanvasOp::Plot, &[x, y, k]) => {
                let k = ink(k)?;
                pixels.set(&c, px(x), px(y), k);
            }
            (CanvasOp::Hline, &[x0, x1, y, k]) => {
                let k = ink(k)?;
                for x in px(x0)..=px(x1).min(c.width().saturating_sub(1)) {
                    pixels.set(&c, x, px(y), k);
                }
            }
            (CanvasOp::Vline, &[x, y0, y1, k]) => {
                let k = ink(k)?;
                for y in px(y0)..=px(y1).min(c.height().saturating_sub(1)) {
                    pixels.set(&c, px(x), y, k);
                }
            }
            (CanvasOp::Fill, &[k]) => {
                let k = ink(k)?;
                pixels.fill(k);
            }
            (CanvasOp::InkAt, &[x, y]) => {
                let (x, y) = inside(&c, x, y)?;
                return Ok(u8_val(i64::from(pixels.ink(&c, x, y))));
            }
            (CanvasOp::Extent, &[x, y, step]) => {
                let (x, y) = inside(&c, x, y)?;
                if step != 1 && step != -1 {
                    return Err(DebugCheck::CanvasStep { step }.into());
                }
                let k = pixels.ink(&c, x, y);
                let mut end = x;
                loop {
                    let next = if step == 1 {
                        end.checked_add(1).filter(|&n| n < c.width())
                    } else {
                        end.checked_sub(1)
                    };
                    match next {
                        Some(n) if pixels.ink(&c, n, y) == k => end = n,
                        _ => break,
                    }
                }
                return Ok(u8_val(i64::from(end)));
            }
            (CanvasOp::Width, []) => return Ok(u8_val(i64::from(c.width()))),
            (CanvasOp::Height, []) => return Ok(u8_val(i64::from(c.height()))),
            (CanvasOp::Pending, []) => {
                return Ok(Val::Num(Value::bool(pixels.dirty.contains(&true))));
            }
            _ => return Err(Unsupported::new(MISTYPED, at).into()),
        }
        Ok(Val::Unit)
    }

    /// Frame `frame` of the sprite `sprite` names, baked from the sheet the
    /// run was handed (ldh-ir's `bake_frame`, the reading the cartridge's
    /// table is made by), cut at the sprite's declared frame.
    fn stamp_objects(&self, sprite: &Val, frame: i64, at: &str) -> R<Vec<StampObject>> {
        let Val::Asset(a) = sprite else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        let decl = &self.model.typed.assets[a.index()];
        let AssetData::Sprite { size, .. } = &decl.data else {
            return Err(Unsupported::new(MISTYPED, at).into());
        };
        if !decl.parts.is_empty() {
            return Err(Unsupported::new(STAMP_PARTED, at).into());
        }
        let Some(image) = self.world.placement.sheets.get(&decl.name) else {
            return Err(Unsupported::new(STAMP_NO_SHEET, at).into());
        };
        let frames = image.asset.frames.unwrap_or(1).max(1);
        let Some(frame) = u32::try_from(frame).ok().filter(|&f| f < frames) else {
            return Err(DebugCheck::Bounds {
                index: frame,
                len: frames as usize,
            }
            .into());
        };
        let declared = (size.width, size.height);
        let ow = i32::from(self.model.profile().oam.object_width);
        let objects: Vec<ArtObject> = image
            .frame_objects(frame, image.frame_px(declared, ow), ow)
            .into_iter()
            .map(|o| ArtObject {
                dx: o.dx as u16,
                dy: o.dy as u16,
                tile: o.tile as u16,
                flip_x: o.flip_x,
                flip_y: o.flip_y,
            })
            .collect();
        let tall = image.object_tiles() as usize * 8;
        Ok(bake_frame(&image.data, &objects, tall, declared))
    }

    /// `save`'s records of the `saved` canvases, after the vars', in
    /// declaration order.
    pub(crate) fn canvas_records(&self) -> Vec<(u16, Vec<u8>)> {
        let cs = &self.model.canvases;
        (cs.list.iter().enumerate())
            .filter(|(_, c)| c.saved)
            .map(|(i, c)| {
                let tag = ldh_ir::canvas::save_tag(&cs.names[i], c);
                (tag, self.world.canvases[i].buf.clone())
            })
            .collect()
    }

    /// A restore's `saved` canvases: each whose record the slot holds, at
    /// its buffer's length, takes it and marks every tile dirty.
    pub(crate) fn restore_canvases(&mut self, records: &[(u16, Vec<u8>)]) {
        let cs = &self.model.canvases;
        for (i, c) in cs.list.iter().enumerate().filter(|(_, c)| c.saved) {
            let tag = ldh_ir::canvas::save_tag(&cs.names[i], c);
            if let Some((_, bytes)) = records
                .iter()
                .find(|(t, b)| *t == tag && b.len() == c.bytes())
            {
                let pixels = &mut self.world.canvases[i];
                pixels.buf.clone_from(bytes);
                pixels.mark_all();
            }
        }
    }
}

/// (`x`, `y`) as a pixel inside `c`, else the bounds check `tile_at`
/// makes, the coordinate past its side named.
fn inside(c: &Canvas, x: i64, y: i64) -> R<(u16, u16)> {
    let side = |v: i64, len: u16| {
        u16::try_from(v)
            .ok()
            .filter(|&n| n < len)
            .ok_or(DebugCheck::Bounds {
                index: v,
                len: usize::from(len),
            })
    };
    Ok((side(x, c.width())?, side(y, c.height())?))
}

fn u8_val(n: RawValue) -> Val {
    Val::Num(Value::new(n, Scalar::U8))
}
