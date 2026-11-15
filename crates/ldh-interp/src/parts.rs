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

use std::collections::{BTreeMap, BTreeSet};

use ldh_ir::{SpriteLook, ast};
use ldh_tables::{Scalar, Value};

use crate::memory::World;
use crate::model::Model;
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

/// The parted sprites a seamless change's stream set carries: those the
/// new scene holds and the old did not, so their tiles are not yet in
/// their slots. Until the first of the set is queued every one of their
/// tiles waits in it, and an assignment retargets them (04 §7 ▸ Sprite
/// parts); once some of the set has gone, which of them went is the
/// placement's slot order, which the host does not give (open question
/// 480), and an assignment queues the part's tiles on top.
#[derive(Clone, Debug, Default)]
pub struct InSet {
    sprites: BTreeSet<usize>,
    /// The set's whole count, to tell that none of it is queued yet.
    whole: u32,
    /// Sprites assigned while their tiles wait in the set: `pending` until
    /// the set is queued.
    retargeted: BTreeSet<usize>,
}

/// A seamless start from `from` to `to`: the sprites whose tiles the new
/// stream set carries.
pub fn set_started(model: &Model<'_>, world: &mut World<'_>, from: usize, to: usize) {
    let sprites = (0..model.typed.assets.len())
        .filter(|&s| !model.typed.assets[s].parts.is_empty())
        .filter(|&s| holds(model, world, to, s) && !holds(model, world, from, s))
        .collect();
    world.in_set = InSet {
        sprites,
        whole: world.stream_left,
        retargeted: BTreeSet::new(),
    };
}

/// After `sprite.part` was assigned: in a scene that holds the sprite,
/// the part's tiles wait in the stream, a part already waiting retargeted
/// rather than queued twice, the stream set's included; behind a scene
/// start's implicit cut they are written at once, and in any other scene
/// nothing is queued.
pub fn assigned(model: &Model<'_>, world: &mut World<'_>, sprite: usize, part: u16) {
    let behind_cut = world.flush_through.is_some_and(|t| world.ticks <= t);
    if behind_cut || !holds(model, world, world.scene_index, sprite) {
        return;
    }
    let set = &mut world.in_set;
    if world.stream_left > 0 && world.stream_left == set.whole && set.sprites.contains(&sprite) {
        set.retargeted.insert(sprite);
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
        return;
    }
    let scene = world.scene_index;
    let kept: BTreeMap<_, _> = std::mem::take(&mut world.part_waiting)
        .into_iter()
        .filter(|&((s, _), _)| holds(model, world, scene, s))
        .collect();
    world.part_waiting = kept;
}

/// Takes up to `room` of the waiting part tiles, in sprite and part
/// order, and gives how many it took.
pub fn take(world: &mut World<'_>, room: u32) -> u32 {
    let mut took = 0;
    for left in world.part_waiting.values_mut() {
        let n = (*left).min(room - took);
        *left -= n;
        took += n;
    }
    world.part_waiting.retain(|_, left| *left > 0);
    took
}

/// The tiles of parts still waiting.
pub fn waiting(world: &World<'_>) -> u32 {
    world.part_waiting.values().sum()
}

/// `sprite.pending`: its parts' tiles have not all landed, in the stream
/// set when they were retargeted there.
pub fn pending(world: &World<'_>, sprite: usize) -> bool {
    world.part_waiting.keys().any(|&(s, _)| s == sprite)
        || (world.stream_left > 0 && world.in_set.retargeted.contains(&sprite))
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
