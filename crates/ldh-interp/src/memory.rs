//! The memory model: program `var`s, the current scene's fields, and actors
//! in slots grouped as the walk visits them, each slot with a generation
//! (04 ▸ 2, 04 ▸ 3), plus the input latch and the random streams.

use std::collections::BTreeMap;

use ldh_ir::Button;
use ldh_tables::RandStream;

use crate::trail::{Trail, TrailLabel};
use crate::value::{ActorRef, Val};

/// Which owner: the current scene, or an actor by group and slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OwnerId {
    Scene,
    Actor { group: usize, slot: usize },
}

impl From<ActorRef> for OwnerId {
    fn from(r: ActorRef) -> Self {
        OwnerId::Actor {
            group: r.group,
            slot: r.slot,
        }
    }
}

/// A trail's place in its owner: idle, running now (taken out to run), or
/// waiting (or not yet started, for a main script) with its state.
pub enum TrailSlot<'a> {
    Idle,
    Running,
    Active(Trail<'a>),
}

impl TrailSlot<'_> {
    pub fn is_idle(&self) -> bool {
        matches!(self, TrailSlot::Idle)
    }
}

/// What a scene and an actor share: fields and trails.
pub struct OwnerState<'a> {
    /// Parallel to the owner's `OwnerDef::fields`.
    pub fields: Vec<Val<'a>>,
    /// One per handler, in declaration order.
    pub handlers: Vec<TrailSlot<'a>>,
    pub main: TrailSlot<'a>,
    /// Each `when` handler's last value, false when the owner starts (04 ▸
    /// 3); unused for other handlers.
    pub edges: Vec<bool>,
    /// Each `every N` handler's ticks to its next firing; unused for others.
    pub every: Vec<u32>,
    /// Each `every N` handler whose countdown reached zero in this tick's
    /// phase 2.
    pub every_due: Vec<bool>,
    /// Each trail's resume point, as the trace's `at` names it.
    pub at: BTreeMap<TrailLabel, &'static str>,
}

impl<'a> OwnerState<'a> {
    pub fn trail(&mut self, label: TrailLabel) -> &mut TrailSlot<'a> {
        match label {
            TrailLabel::Main => &mut self.main,
            TrailLabel::Handler(i) => &mut self.handlers[i],
        }
    }
}

/// A slot's actor: reserved by a spawn this tick, then live from phase 5.
pub struct Actor<'a> {
    pub state: OwnerState<'a>,
    pub live: bool,
    /// Killed this tick: it runs nothing more, is entered by nothing, and
    /// reads as not alive; phase 5 frees it (04 ▸ 3).
    pub killed: bool,
}

/// One walk group's slots and their generations.
pub struct Group<'a> {
    pub slots: Vec<Option<Actor<'a>>>,
    pub generations: Vec<u8>,
}

/// The input latch's sample: the buttons held, opposing directions masked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(u8);

impl Buttons {
    fn bit(b: Button) -> u8 {
        1 << (b as u8)
    }

    /// Phase 1's sample of `held` (04 ▸ 3): Up with Down, and Left with
    /// Right, read as neither, before any edge is computed.
    pub fn latch(held: &[Button]) -> Self {
        let mut bits = held.iter().fold(0, |acc, b| acc | Self::bit(*b));
        for (x, y) in [(Button::Up, Button::Down), (Button::Left, Button::Right)] {
            let pair = Self::bit(x) | Self::bit(y);
            if bits & pair == pair {
                bits &= !pair;
            }
        }
        Buttons(bits)
    }

    pub fn has(self, b: Button) -> bool {
        self.0 & Self::bit(b) != 0
    }
}

/// The whole mutable state of a run.
pub struct World<'a> {
    pub vars: Vec<Val<'a>>,
    pub scene_index: usize,
    pub scene: OwnerState<'a>,
    pub groups: Vec<Group<'a>>,
    /// Reserved and live actors in spawn order, for the trace's `actors`.
    pub spawn_order: Vec<(usize, usize)>,
    pub ticks: u32,
    pub held: Buttons,
    pub prev: Buttons,
    /// The scene's default stream, then the named streams in declaration
    /// order.
    pub rng: Vec<RandStream>,
    /// The issuer of the `suspend others` in force: its owner and trail.
    pub suspender: Option<(OwnerId, TrailLabel)>,
    /// The scene a `goto` issued this tick changes to in phase 5.
    pub goto: Option<usize>,
    /// How deep `emit`s are nested now.
    pub emit_depth: u32,
}

impl<'a> World<'a> {
    pub fn owner(&self, id: OwnerId) -> Option<&OwnerState<'a>> {
        match id {
            OwnerId::Scene => Some(&self.scene),
            OwnerId::Actor { group, slot } => {
                self.groups[group].slots[slot].as_ref().map(|a| &a.state)
            }
        }
    }

    pub fn owner_mut(&mut self, id: OwnerId) -> Option<&mut OwnerState<'a>> {
        match id {
            OwnerId::Scene => Some(&mut self.scene),
            OwnerId::Actor { group, slot } => self.groups[group].slots[slot]
                .as_mut()
                .map(|a| &mut a.state),
        }
    }

    pub fn actor(&self, id: OwnerId) -> Option<&Actor<'a>> {
        match id {
            OwnerId::Scene => None,
            OwnerId::Actor { group, slot } => self.groups[group].slots[slot].as_ref(),
        }
    }

    /// Whether `id` was killed this tick (the scene never is).
    pub fn killed(&self, id: OwnerId) -> bool {
        self.actor(id).is_some_and(|a| a.killed)
    }

    /// The actor a reference names, if its slot still holds that
    /// generation.
    pub fn resolve(&self, r: ActorRef) -> Option<&Actor<'a>> {
        let g = &self.groups[r.group];
        (g.generations[r.slot] == r.generation)
            .then(|| g.slots[r.slot].as_ref())
            .flatten()
    }

    /// A reference to the actor in a slot now.
    pub fn reference(&self, group: usize, slot: usize) -> ActorRef {
        ActorRef {
            group,
            slot,
            generation: self.groups[group].generations[slot],
        }
    }

    /// The live actors in walk order (04 ▸ 3): groups in order, slots in
    /// index order; reserved slots are not live yet.
    pub fn live(&self) -> Vec<OwnerId> {
        let mut out = Vec::new();
        for (group, g) in self.groups.iter().enumerate() {
            for (slot, a) in g.slots.iter().enumerate() {
                if a.as_ref().is_some_and(|a| a.live) {
                    out.push(OwnerId::Actor { group, slot });
                }
            }
        }
        out
    }

    /// Whether trail `label` of `owner` is frozen now: a `suspend others`
    /// is in force and this is not its issuer (04 ▸ 5).
    pub fn frozen(&self, owner: OwnerId, label: TrailLabel) -> bool {
        self.suspender.is_some_and(|s| s != (owner, label))
    }

    pub fn pressed(&self, b: Button) -> bool {
        self.held.has(b) && !self.prev.has(b)
    }

    pub fn released(&self, b: Button) -> bool {
        !self.held.has(b) && self.prev.has(b)
    }
}
