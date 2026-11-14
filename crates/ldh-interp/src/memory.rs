//! The memory model: program `var`s, the current scene's fields, and actors
//! in slots grouped as the walk visits them, each slot with a generation
//! (04 ▸ 2, 04 ▸ 3), plus the input latch and the random streams.

use std::collections::{BTreeMap, HashMap};

use ldh_ir::Button;
use ldh_tables::RandStream;

use crate::consts::Constant;
use crate::error::DebugCheck;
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
    pub fields: Vec<Val>,
    /// One per handler, in declaration order.
    pub handlers: Vec<TrailSlot<'a>>,
    pub main: TrailSlot<'a>,
    /// Each `when` handler's last value, false when the owner starts (04 ▸
    /// 3); unused for other handlers.
    pub edges: Vec<bool>,
    /// Each `every N` handler's ticks to its next firing; unused for others.
    pub every: Vec<u64>,
    /// Each `every N` handler whose countdown reached zero in a phase 2
    /// since its last unfrozen turn (rulings ▸ Fiftieth round 3: a firing
    /// is delayed past frozen turns, never dropped by them).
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

/// One walk group's slots and their generations. A generation counts every
/// reuse here; the ROM and the trace keep its low 8 bits, which wrap.
pub struct Group<'a> {
    pub slots: Vec<Option<Actor<'a>>>,
    pub generations: Vec<u32>,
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

/// The `suspend others` in force: the trail that issued it, and how many
/// of its bodies that trail is inside. Nested suspensions union, so it
/// ends when the last of them is left (04 ▸ 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suspension {
    pub issuer: (OwnerId, TrailLabel),
    pub depth: u32,
    /// What it freezes: every other trail (`suspend others`, None), or
    /// the actors of the walk groups whose bits are set (`suspend K`, the
    /// groups of the kinds named; open question 429).
    pub only: Option<u64>,
}

/// The whole mutable state of a run.
pub struct World<'a> {
    pub vars: Vec<Val>,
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
    /// The `suspend others` in force, if one is.
    pub suspension: Option<Suspension>,
    /// The scene a `goto` issued this tick changes to in phase 5.
    pub goto: Option<usize>,
    /// How deep `emit`s are nested now.
    pub emit_depth: u32,
    /// How deep `eval` is nested now, in depth.rs's units.
    pub depth: u32,
    /// The steps this tick has run (exec.rs ▸ STEPS_PER_TICK).
    pub steps: u32,
    /// The steps a tick may run before it stops with `Limit::StepBudget`.
    pub step_budget: u32,
    /// The top-level constants read so far (consts.rs).
    pub consts: HashMap<ldh_ir::ast::GlobalId, Constant>,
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
    /// generation; this is the one test of whether a reference reads as
    /// `none` (03 ▸ Optional references). The ROM keeps only a generation's
    /// low 8 bits, so a reference that differs from its slot past them
    /// would read as live there: a debug check (03 ▸ Actor references).
    pub fn resolve(&self, r: ActorRef) -> Result<Option<&Actor<'a>>, DebugCheck> {
        let g = &self.groups[r.group];
        let now = g.generations[r.slot];
        if now == r.generation {
            return Ok(g.slots[r.slot].as_ref());
        }
        if now as u8 == r.generation as u8 && g.slots[r.slot].is_some() {
            return Err(DebugCheck::WrappedGeneration);
        }
        Ok(None)
    }

    /// `r` as it reads now: None once its slot is freed or reused.
    pub fn present(&self, r: Option<ActorRef>) -> Result<Option<ActorRef>, DebugCheck> {
        match r {
            Some(r) if self.resolve(r)?.is_some() => Ok(Some(r)),
            _ => Ok(None),
        }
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
        self.suspension.is_some_and(|s| {
            s.issuer != (owner, label)
                && match (s.only, owner) {
                    (None, _) => true,
                    (Some(mask), OwnerId::Actor { group, .. }) => mask >> group & 1 == 1,
                    (Some(_), OwnerId::Scene) => false,
                }
        })
    }

    /// Trail `me` reaches a `suspend others`: whether it issues now. It
    /// does when none is in force or its own is (nesting); otherwise the
    /// one in force came first and `me` waits for it to end (04 ▸ 5).
    pub fn issue(&mut self, me: (OwnerId, TrailLabel), only: Option<u64>) -> bool {
        match &mut self.suspension {
            None => {
                self.suspension = Some(Suspension {
                    issuer: me,
                    depth: 1,
                    only,
                });
                true
            }
            Some(s) if s.issuer == me => {
                s.depth += 1;
                true
            }
            Some(_) => false,
        }
    }

    /// Trail `me` has left `n` of its `suspend others` bodies; the
    /// suspension ends with the last.
    pub fn release(&mut self, me: (OwnerId, TrailLabel), n: u32) {
        if n == 0 {
            return;
        }
        if let Some(s) = &mut self.suspension
            && s.issuer == me
        {
            s.depth = s.depth.saturating_sub(n);
            if s.depth == 0 {
                self.suspension = None;
            }
        }
    }

    pub fn pressed(&self, b: Button) -> bool {
        self.held.has(b) && !self.prev.has(b)
    }

    pub fn released(&self, b: Button) -> bool {
        !self.held.has(b) && self.prev.has(b)
    }
}
