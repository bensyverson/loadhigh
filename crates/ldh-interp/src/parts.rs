//! Sprite parts (04 §7 ▸ Sprite parts): each parted sprite's look, one
//! variant of every part, which starts at power-on in the first variant of
//! each and lasts the program's life; and the tiles an assignment adds to
//! the stream in a scene whose tile set holds the sprite, which the
//! sprite's `pending` waits on. Which tiles a part draws in and which
//! scenes hold a sprite are the placement's (change.rs ▸ Placement).
//!
//! A part's tiles are counted part by part: a tile two parts draw in is
//! counted under each, which the placement's union would not (open
//! question 475).
//!
//! What the slots show is [`Loaded`]: the look every slot was loaded at
//! when the sprite's tiles were last loaded whole (power-on, a cut, an
//! assignment behind the implicit cut), and each tile that landed since
//! with the look it landed at. A part's streamed tiles land in its slots'
//! order, both tiles of each, top first (question 783 (a)), so a tick
//! that lands half a slot shows its top tile new and its bottom old, as
//! the cartridge's queue does.

use std::collections::BTreeMap;

use ldh_ir::{SpriteLook, ast};
use ldh_tables::{PARTS_STARVE_TICKS, Scalar, Value};
use ldh_target::Write;

use crate::memory::World;
use crate::model::Model;
use crate::queue::Append;
use crate::value::Val;

/// Each asset's look, by asset index: its parts' variants, as enum
/// values; empty for an asset with no parts.
pub fn power_on(typed: &ast::Program) -> Vec<Vec<Val>> {
    typed
        .assets
        .iter()
        .map(|a| {
            let first = Val::Num(Value::new(0, Scalar::U8));
            vec![first; a.parts.len()]
        })
        .collect()
}

/// What each parted sprite's slots hold: the look they were last loaded
/// at whole, and each tile streamed since, by (asset, slot, tile: 0 top,
/// 1 bottom), with the look it landed at.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    whole: Vec<Vec<u16>>,
    landed: BTreeMap<(usize, u16, u8), Vec<u16>>,
}

impl Loaded {
    /// Every slot under the first variant of each part.
    pub fn power_on(typed: &ast::Program) -> Self {
        Loaded {
            whole: typed
                .assets
                .iter()
                .map(|a| vec![0; a.parts.len()])
                .collect(),
            landed: BTreeMap::new(),
        }
    }

    /// The look tile `tile` (0 top, 1 bottom) of slot `slot` of asset
    /// `sprite` was loaded at.
    pub fn look(&self, sprite: usize, slot: u16, tile: u8) -> &[u16] {
        match self.landed.get(&(sprite, slot, tile)) {
            Some(l) => l,
            None => self.whole.get(sprite).map_or(&[], Vec::as_slice),
        }
    }

    /// Every slot of `sprite` loaded under `look`.
    fn load(&mut self, sprite: usize, look: Vec<u16>) {
        if let Some(w) = self.whole.get_mut(sprite) {
            *w = look;
        }
        self.landed.retain(|&(s, _, _), _| s != sprite);
    }
}

/// Asset `sprite`'s look now, each part's variant as a number.
fn look_now(world: &World<'_>, sprite: usize) -> Vec<u16> {
    world.looks[sprite]
        .iter()
        .map(|v| v.int("").unwrap_or(0) as u16)
        .collect()
}

/// Every slot of `sprite` loaded under its look now.
fn load(world: &mut World<'_>, sprite: usize) {
    let look = look_now(world, sprite);
    world.parts_loaded.load(sprite, look);
}

/// A seamless start from `from` to `to`: each parted sprite the new scene
/// holds and the old did not has its first part, which draws in every slot,
/// waiting under the look, whether or not a stream set carries anything, as
/// the cartridge's `PartsSeamless` queues it (04 §7 ▸ Sprite parts,
/// question 853 (b)).
pub fn set_started(model: &Model<'_>, world: &mut World<'_>, from: usize, to: usize) {
    for s in 0..model.typed.assets.len() {
        let a = &model.typed.assets[s];
        if a.parts.is_empty() || !holds(model, world, to, s) || holds(model, world, from, s) {
            continue;
        }
        let key = (a.name.clone(), a.parts[0].name.clone());
        let tiles = world.placement.part_tiles.get(&key).copied().unwrap_or(0);
        if tiles > 0 {
            world.part_waiting.insert((s, 0), tiles);
        }
    }
}

/// After `sprite.part` was assigned: in a scene that holds the sprite,
/// the part's tiles wait in the stream, a part already waiting starting
/// over rather than queued twice; behind a scene start's implicit cut they
/// are written at once, and in any other scene nothing is queued.
pub fn assigned(model: &Model<'_>, world: &mut World<'_>, sprite: usize, part: u16) {
    if world.flushed() {
        load(world, sprite);
        return;
    }
    if !holds(model, world, world.scene_index, sprite) {
        return;
    }
    let a = &model.typed.assets[sprite];
    let key = (a.name.clone(), a.parts[usize::from(part)].name.clone());
    let tiles = world.placement.part_tiles.get(&key).copied().unwrap_or(0);
    if tiles > 0 {
        world.part_waiting.insert((sprite, part), tiles);
    }
}

/// Whether scene `scene`'s tile set holds asset `sprite`.
fn holds(model: &Model<'_>, world: &World<'_>, scene: usize, sprite: usize) -> bool {
    let key = (
        model.scenes[scene].name.to_owned(),
        model.typed.assets[sprite].name.clone(),
    );
    world.placement.holds.contains(&key)
}

/// A scene start: a cut loads every look whole, and a seamless change
/// keeps waiting only the tiles of sprites the new scene holds (04: "any
/// scene change discards what is left in the stream for slots the new
/// scene does not hold").
pub fn scene_start(model: &Model<'_>, world: &mut World<'_>, seamless: bool) {
    if !seamless {
        world.part_waiting.clear();
        for s in 0..model.typed.assets.len() {
            load(world, s);
        }
        return;
    }
    let scene = world.scene_index;
    let kept: BTreeMap<_, _> = std::mem::take(&mut world.part_waiting)
        .into_iter()
        .filter(|&((s, _), _)| holds(model, world, scene, s))
        .collect();
    world.part_waiting = kept;
}

/// Takes up to `room` of the waiting part tiles, in the cartridge's sprite
/// order and then part order, and gives how many it took; `room` is even,
/// since the cartridge streams a unit, a slot's two tiles, in one entry
/// (04 §7 ▸ Sprite parts), so a part's count stays even. Each lands in its
/// part's next slot tile under the look now (where the host gave the
/// sprite's art).
pub fn take(model: &Model<'_>, world: &mut World<'_>, room: u32) -> u32 {
    let mut took = 0;
    let mut landed = Vec::new();
    for (s, p) in stream_order(model, &world.part_waiting) {
        let left = world.part_waiting.get_mut(&(s, p)).expect("a waiting part");
        let n = (*left).min(room - took);
        let a = &model.typed.assets[s];
        let key = (a.name.clone(), a.parts[usize::from(p)].name.clone());
        let total = world.placement.part_tiles.get(&key).copied().unwrap_or(0);
        if let Some(art) = world.placement.parts.get(&a.name) {
            let slots: Vec<u16> = (0..art.slots.len())
                .filter(|&i| art.slots[i].mask & (1 << p) != 0)
                .map(|i| i as u16)
                .collect();
            let first = total.saturating_sub(*left);
            for k in first..first + n {
                if let Some(&slot) = slots.get((k / 2) as usize) {
                    landed.push((s, slot, (k % 2) as u8));
                }
            }
        }
        *left -= n;
        took += n;
    }
    world.part_waiting.retain(|_, left| *left > 0);
    for (s, slot, tile) in landed {
        let look = look_now(world, s);
        world.parts_loaded.landed.insert((s, slot, tile), look);
    }
    took
}

/// The waiting parts in the order the cartridge streams them: by sprite as
/// the backend places it (ldh-ir's `sprite_order`, the first kind that draws
/// it, in kind order), then by part. A sprite no kind draws cannot be
/// spawned, so nothing waits for one; any that did would follow, in key
/// order, so none is dropped.
fn stream_order(
    model: &Model<'_>,
    waiting: &std::collections::BTreeMap<(usize, u16), u32>,
) -> Vec<(usize, u16)> {
    let mut out = Vec::with_capacity(waiting.len());
    for a in ldh_ir::ast::sprite_order(model.typed) {
        let s = a.index();
        for (&key, _) in waiting.range((s, 0)..=(s, u16::MAX)) {
            out.push(key);
        }
    }
    for &key in waiting.keys() {
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// The tiles of parts still waiting.
pub fn waiting(world: &World<'_>) -> u32 {
    world.part_waiting.values().sum()
}

/// `sprite.pending`: its parts' tiles have not all landed.
pub fn pending(world: &World<'_>, sprite: usize) -> bool {
    world.part_waiting.keys().any(|&(s, _)| s == sprite)
}

/// Queues `units` part units, the last of the tick's writes: each one entry
/// charged `part_charge`, which the drain copies from the sprite store (04
/// §7 ▸ Sprite parts).
pub(crate) fn queue_units(model: &Model<'_>, world: &mut World<'_>, units: u32, how: Append) {
    let p = model.profile();
    let length = ldh_ir::lir::UNIT_BYTES as u16;
    for k in 0..units {
        // A unit starts on an even tile, so its 32 bytes lie within a page;
        // which slots the parts draw in is the placement's.
        let tile = (2 * k as u16) % (p.vram.tiles & !1);
        if let Some(address) = p.vram.tile_address(tile) {
            let w = Write { address, length };
            world
                .queue
                .write_unit(&p.write_budget, w, how, &mut world.screen);
        }
    }
}

/// Phase 6's end, after the stream took `took` tiles: a tick that took none
/// while a part waits counts one, up to [`PARTS_STARVE_TICKS`].
pub(crate) fn count_starved(world: &mut World<'_>, took: u32) {
    world.parts_starved = if took > 0 || world.part_waiting.is_empty() {
        0
    } else {
        PARTS_STARVE_TICKS.min(world.parts_starved + 1)
    };
}

/// A tick's start, the cartridge's `PartsDue`: after
/// [`PARTS_STARVE_TICKS`] ticks in a row queued no unit with a part
/// waiting, what earlier ticks left queued drains, then one unit drains
/// alone, so no group is applied in part and no queue grows (04 §7 ▸ Sprite
/// parts). A tick that starts with the display off has no such frame (a
/// faded cut's armed tick starts with it on), and the tick after a
/// `seamless` start, which opens with the map draw, leaves it to the next.
pub(crate) fn force(model: &Model<'_>, world: &mut World<'_>) {
    let off = world.flushed() && !crate::cut::arms_in_this_tick(world);
    if world.parts_starved < PARTS_STARVE_TICKS || off || world.queue.draw_open() {
        return;
    }
    let b = &model.profile().write_budget;
    world.queue.drain_between_ticks(b, &mut world.screen);
    let took = take(model, world, 2);
    queue_units(model, world, took / 2, Append::default());
    world.queue.drain_between_ticks(b, &mut world.screen);
    world.parts_starved = 0;
    // The drains may have landed what a seamless change was `loading`.
    crate::change::after_drain(world);
}

/// Each parted sprite's look as the record traces it.
pub fn traced(model: &Model<'_>, world: &World<'_>) -> BTreeMap<String, SpriteLook> {
    let typed = model.typed;
    typed
        .assets
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.parts.is_empty())
        .map(|(i, a)| {
            let variants = a
                .parts
                .iter()
                .zip(&world.looks[i])
                .map(|(p, v)| {
                    let k = v.int("").unwrap_or(0) as usize;
                    let name = typed.enums[p.ty.index()]
                        .members
                        .get(k)
                        .cloned()
                        .unwrap_or_default();
                    (p.name.clone(), name)
                })
                .collect();
            let look = SpriteLook {
                variants,
                pending: pending(world, i),
            };
            (a.name.clone(), look)
        })
        .collect()
}
