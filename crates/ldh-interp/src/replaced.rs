//! A full recycling pool's spawn, and the replaced member whose trail is
//! running (04 ▸ 3 ▸ Recycling pools, Revision 216; question 430 (a),
//! rulings ▸ Eighty-eighth round 3).
//!
//! The replaced member dies at the spawn: its waiting trails' `finally`
//! bodies run there, its generation is bumped, a suspension it issued
//! ends, and the new member takes the slot. A trail of its that is
//! running, up the stack of the code that reached the spawn (the spawner
//! itself, or an emitter whose handler spawns), has its frames held by
//! the call that runs it, so its death waits until it regains control:
//! the old member is kept aside as a [`Ghost`], the slot is the new
//! member's, and when that trail next runs (exec.rs ▸ run, at the end of
//! the statement that replaced it, or the spawner's spawn itself) the old
//! member is swapped back into the slot, its trail stops as at its own
//! `kill self`, and its `finally` bodies run with its old fields. A
//! `finally` only writes (D-FINALLY-EFFECT), so no other owner's code
//! runs while the old member is swapped in. Once its last running trail
//! is put back (scheduler.rs ▸ resume, cut.rs), the old member is gone.

use crate::error::{R, Unsupported};
use crate::exec::Exec;
use crate::memory::{Actor, OwnerId, OwnerState, TrailSlot, World};
use crate::trail::TrailLabel;

/// What a recycling spawn stops as when the member it would replace is
/// running code outside its trails, which no trail of its could stop at.
/// No checked program reaches it: a guard or a condition calls no proc
/// (D-PROC-IN-EXPRESSION), a `finally` phase 5 runs spawns nothing
/// (D-FINALLY-EFFECT), and a member's defaults run before it joins the
/// spawn order.
const RECYCLES_OUTSIDE_TRAILS: &str =
    "a recycling spawn that replaces an actor whose code is running outside its trails";

/// What a recycling spawn stops as when the slot it would take holds a
/// replaced member swapped in to run its `finally` bodies, which only
/// write (D-FINALLY-EFFECT), so no checked program reaches it.
const RECYCLES_A_GHOST: &str =
    "a recycling spawn into a slot whose replaced actor's `finally` bodies are running";

/// A replaced member whose trail was running when the spawn took its slot.
pub struct Ghost<'a> {
    group: usize,
    slot: usize,
    /// The replaced member's generation, which its running code started
    /// under.
    generation: u32,
    /// The member out of the slot, with the generation the slot has while
    /// it holds it: the replaced member, or, while that one is swapped in,
    /// the slot's own.
    aside: (Option<Actor<'a>>, u32),
    /// Whether the replaced member is in the slot now.
    swapped_in: bool,
}

/// Whether one of `state`'s trails is running now, up the stack.
fn running(state: &OwnerState<'_>) -> bool {
    state
        .handlers
        .iter()
        .chain(std::iter::once(&state.main))
        .any(|t| matches!(t, TrailSlot::Running))
}

/// The generation `owner`'s code runs under: its slot's now; the scene's
/// never changes.
pub fn incarnation(world: &World<'_>, owner: OwnerId) -> u32 {
    match owner {
        OwnerId::Scene => 0,
        OwnerId::Actor { group, slot } => world.groups[group].generations[slot],
    }
}

/// The ghost of `owner`'s member of `generation`, if it was replaced.
fn find(world: &World<'_>, owner: OwnerId, generation: u32) -> Option<usize> {
    let OwnerId::Actor { group, slot } = owner else {
        return None;
    };
    world
        .replaced
        .iter()
        .position(|g| (g.group, g.slot, g.generation) == (group, slot, generation))
}

/// Trades ghost `i`'s member aside for its slot's.
fn swap(world: &mut World<'_>, i: usize) {
    let g = &mut world.replaced[i];
    let group = &mut world.groups[g.group];
    std::mem::swap(&mut group.slots[g.slot], &mut g.aside.0);
    std::mem::swap(&mut group.generations[g.slot], &mut g.aside.1);
    g.swapped_in = !g.swapped_in;
}

/// Puts `owner`'s member of `generation` back in its slot if it was
/// replaced, so its code reads and writes its own fields; whether it was.
pub fn swap_in(world: &mut World<'_>, owner: OwnerId, generation: u32) -> bool {
    let Some(i) = find(world, owner, generation) else {
        return false;
    };
    if !world.replaced[i].swapped_in {
        swap(world, i);
    }
    true
}

/// Puts `owner`'s member of `generation` back in its slot if a recycling
/// spawn replaced it and the slot holds the member that replaced it;
/// whether it did. The code that spawned runs as that member, however its
/// spawn was reached (a default of the spawned member that spawns again,
/// say): a spawner whose spawn replaced it reads its arguments from its
/// own fields, and stops at the spawn (04 ▸ 3, Revision 216).
pub fn swap_in_displaced(world: &mut World<'_>, owner: OwnerId, generation: u32) -> bool {
    match find(world, owner, generation) {
        Some(i) if !world.replaced[i].swapped_in => {
            swap(world, i);
            true
        }
        _ => false,
    }
}

/// Takes `owner`'s replaced member of `generation` out of its slot again,
/// giving the slot back to the member that replaced it.
pub fn swap_out(world: &mut World<'_>, owner: OwnerId, generation: u32) {
    if let Some(i) = find(world, owner, generation)
        && world.replaced[i].swapped_in
    {
        swap(world, i);
    }
}

/// Puts trail `label` of `owner`, which ran as its member of
/// `generation`, back as `after`: into that member, which, if it was
/// replaced while the trail ran, is gone once no trail of it is running.
pub fn put_back<'a>(
    world: &mut World<'a>,
    owner: OwnerId,
    label: TrailLabel,
    generation: u32,
    after: TrailSlot<'a>,
) {
    let ghost = find(world, owner, generation);
    if let Some(i) = ghost
        && !world.replaced[i].swapped_in
    {
        swap(world, i);
    }
    if let Some(o) = world.owner_mut(owner) {
        *o.trail(label) = after;
    }
    let Some(i) = ghost else { return };
    swap(world, i);
    let gone = world.replaced[i]
        .aside
        .0
        .as_ref()
        .is_none_or(|a| !running(&a.state));
    if gone {
        world.replaced.remove(i);
    }
}

impl<'a> Exec<'_, 'a> {
    /// The slot a spawn into full group `g` takes: none for a pool that
    /// does not recycle; for a `recycle` pool its oldest member's, the one
    /// whose spawn ran earliest (reserved or killed this tick counting like
    /// any other), which dies at the statement: its waiting trails'
    /// `finally` bodies run, its generation is bumped and a suspension it
    /// issued ends, and the slot is free for the new member (04 ▸ 3,
    /// Revision 21). A trail of it running up the stack dies when it
    /// regains control, the member kept aside until then (this module's
    /// head; Revision 216).
    pub(crate) fn recycle(&mut self, g: usize, at: &str) -> R<Option<usize>> {
        if !self.model.groups[g].recycle {
            return Ok(None);
        }
        let Some(&(_, slot)) = self.world.spawn_order.iter().find(|&&(x, _)| x == g) else {
            return Ok(None);
        };
        let ghostly = self
            .world
            .replaced
            .iter()
            .any(|x| (x.group, x.slot, x.swapped_in) == (g, slot, true));
        if ghostly {
            return Err(Unsupported::new(RECYCLES_A_GHOST, at).into());
        }
        let old = OwnerId::Actor { group: g, slot };
        let is_running = self.world.owner(old).is_some_and(running);
        if self.owner == old && !is_running {
            return Err(Unsupported::new(RECYCLES_OUTSIDE_TRAILS, at).into());
        }
        crate::lifecycle::abort_trails(self.model, self.world, old)?;
        if is_running {
            let generation = self.world.groups[g].generations[slot];
            let mut member = self.world.groups[g].slots[slot].take();
            if let Some(a) = member.as_mut() {
                a.killed = true;
            }
            self.world.replaced.push(Ghost {
                group: g,
                slot,
                generation,
                aside: (member, generation),
                swapped_in: false,
            });
        }
        crate::lifecycle::free_slot(self.world, g, slot);
        Ok(Some(slot))
    }
}
