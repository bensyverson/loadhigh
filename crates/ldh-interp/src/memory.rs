//! The memory model: program `var`s, the current scene's fields, and actors
//! in slots grouped as the walk visits them, each slot with a generation
//! (04 ▸ 2, 04 ▸ 3), plus the input latch and the random streams.

use std::collections::{BTreeMap, HashMap};

use ldh_ir::Button;
use ldh_ir::ast::{Frozen, PoolId, Suspended};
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
    /// Each trail's resume point: the statement it last began, which the
    /// trace's `at` names (wlog.rs ▸ statement_name).
    pub at: BTreeMap<TrailLabel, &'a ldh_ir::ast::Stmt>,
    /// An actor's animation counter (assets.rs ▸ anim_step): the runtime's,
    /// not a field (09 ▸ Animations).
    pub anim_t: u32,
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
    /// The kind its actors are, as model.rs numbers kinds.
    pub kind: usize,
    /// The pool it is, or None for a single kind.
    pub pool: Option<PoolId>,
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

/// The suspension in force: the trail that issued it, and what each of
/// the `suspend` bodies that trail is inside freezes (`others`, or the
/// kinds it names). Nested suspensions union (04 ▸ 5): what is frozen is
/// what any level freezes, and it ends when the last level is left.
#[derive(Clone, Debug, PartialEq)]
pub struct Suspension<'a> {
    pub issuer: (OwnerId, TrailLabel),
    pub levels: Vec<&'a Suspended>,
    /// Levels an abort has left, newest last, still in force until the
    /// abort's caller commits them (World::commit): a trail the abort
    /// stops keeps its suspension to phase 5 (04 ▸ 5).
    pub left: Vec<&'a Suspended>,
}

/// Whether a level freezing `which` freezes `owner`'s trails (the issuer's
/// own trail aside): every owner for `others`, and for `suspend walkers,
/// shots` the members of the pools named and the actors of the kinds
/// named, single and pooled (04 ▸ 5; open question 429).
fn freezes(which: &Suspended, owner: OwnerId, groups: &[Group<'_>]) -> bool {
    match (which, owner) {
        (Suspended::Others, _) => true,
        (Suspended::Named(names), OwnerId::Actor { group, .. }) => {
            let g = &groups[group];
            names.iter().any(|n| match n {
                Frozen::Kind(k) => k.index() == g.kind,
                Frozen::Pool(p) => g.pool == Some(*p),
            })
        }
        (Suspended::Named(_), OwnerId::Scene) => false,
    }
}

/// Removes one level freezing `which` (the same statement's) from `levels`.
fn remove_level<'a>(levels: &mut Vec<&'a Suspended>, which: &'a Suspended) {
    if let Some(i) = levels.iter().rposition(|l| std::ptr::eq(*l, which)) {
        levels.remove(i);
    }
}

/// The whole mutable state of a run.
pub struct World<'a> {
    pub vars: Vec<Val>,
    pub scene_index: usize,
    pub scene: OwnerState<'a>,
    pub groups: Vec<Group<'a>>,
    /// Reserved and live actors in spawn order, for the trace's `actors`.
    pub spawn_order: Vec<(usize, usize)>,
    /// The sound effects a `play` requested in the tick running or just
    /// run, what a test's `played` reads (07 ▸ `ldh test`).
    pub played: Vec<ldh_ir::ast::AssetId>,
    /// While a test's condition is judged beside a companion, what it
    /// read that the record does not carry (observe.rs); None otherwise.
    pub observed: Option<Vec<crate::companion::Observation>>,
    pub ticks: u32,
    pub held: Buttons,
    pub prev: Buttons,
    /// The scene's default stream, then the named streams in declaration
    /// order.
    pub rng: Vec<RandStream>,
    /// The suspension in force, if one is.
    pub suspension: Option<Suspension<'a>>,
    /// The scene a `goto` issued this tick changes to in phase 5, and
    /// whether the change is `seamless`.
    pub goto: Option<(usize, bool)>,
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
    /// Each map asset's shadow, by asset index, once loaded by its scene's
    /// start or written (assets.rs); None reads the map's data.
    pub maps: Vec<Option<crate::assets::Grid>>,
    /// The current scene's map, if it shows one.
    pub scene_map: Option<ldh_ir::ast::AssetId>,
    /// The statement running now, which a write is logged as.
    pub cur: Option<&'a ldh_ir::ast::Stmt>,
    /// This tick's writes to compared fields, in order (06 ▸ write log).
    pub wlog: Vec<(String, &'a ldh_ir::ast::Stmt)>,
    /// The write queue's visible lane (queue.rs).
    pub queue: crate::queue::Queue,
    /// The glyphs the visible lane has landed, and the fade (screen.rs).
    pub screen: crate::screen::Screen,
    /// The last tick whose drain is a scene start's display-off flush:
    /// the `goto`'s tick and the new scene's first (04 §7 ▸ Scene start).
    pub flush_through: Option<u32>,
    /// A cut's body is running, between ticks, with the display off
    /// (cut.rs).
    pub in_cut_body: bool,
    /// The `cut` that has issued and not yet ended (cut.rs).
    pub cut: Option<crate::cut::Cutting<'a>>,
    /// The ticks, from the first to before the second, in which every
    /// owner is suspended: the fade-in a `goto` in a cut's body hands the
    /// new scene (cut.rs).
    pub fade_in: Option<(u32, u32)>,
    /// A faded cut whose body has run: its armed tick and N, until the
    /// fade in ends (cut.rs ▸ shade).
    pub shade_in: Option<(u32, u32)>,
    /// A `seamless` start's map draw, queued after the `goto`'s tick's
    /// drain as the head of the new scene's first group (view.rs).
    pub seamless_draw: Option<crate::view::SeamlessDraw>,
    /// The run's warnings so far (warn.rs).
    pub warnings: crate::warn::Warnings,
    /// `camera`, a `v2` of `px` (view.rs).
    pub camera: Val,
    /// The palette `bg.pal` last set in this scene; None for the identity,
    /// BGP `$E4`, which every scene starts at (04 §7 ▸ The background's
    /// palette).
    pub bg_pal: Option<ldh_ir::ast::AssetId>,
    /// What the record carries (wlog.rs).
    pub shape: crate::wlog::TraceShape,
    /// The hardware layer's sound state between publications (sound.rs).
    pub sound_step: ldh_target::sound::SoundStep,
    /// The sound step's writes for the tick just run, the record's `sound`.
    pub sound: Vec<(u16, u8)>,
    /// The current song and its state (music.rs).
    pub music: crate::music::Current,
    /// The `music` statements the tick running or just run made, in order.
    pub music_events: Vec<crate::music::MusicEvent>,
    /// The inline tone sounding, if one is (effects.rs).
    pub effect: Option<crate::effects::Playing>,
    /// The seamless change in progress, if one is (change.rs).
    pub change: Option<crate::change::Change>,
    /// The stream set's tiles not yet queued.
    pub stream_left: u32,
    /// The placement's tables, as the run's host gives them.
    pub placement: crate::change::Placement,
    /// Each asset's look, by asset index (parts.rs).
    pub looks: Vec<Vec<Val>>,
    /// The tiles of each (sprite, part) still to stream.
    pub part_waiting: std::collections::BTreeMap<(usize, u16), u32>,
    /// Each asset's slots as video memory holds them (parts.rs ▸ Loaded).
    pub parts_loaded: crate::parts::Loaded,
    /// How long each stream has queued nothing (starve.rs). Never traced.
    pub starved: crate::starve::Starved,
    /// Scene starts since power-on, a power cycle's included (lifecycle.rs
    /// ▸ start_scene): a reference made under another epoch names an actor
    /// that ended with its scene, so it reads `none`. Never traced.
    pub epoch: u32,
    /// Save memory, the `.sav` image (save.rs).
    pub sram: crate::save::Battery,
    /// What the current scene's bands gave each line at the last phase 6
    /// (raster.rs).
    pub bands: crate::raster::Bands,
    /// The scanline a band's value is being evaluated for, which `line`
    /// reads (raster.rs).
    pub band_line: Option<u8>,
    /// Members a recycling spawn replaced while a trail of theirs ran,
    /// kept aside until it regains control (replaced.rs).
    pub replaced: Vec<crate::replaced::Ghost<'a>>,
    /// `it` of each `any` or `all` whose predicate is being evaluated,
    /// innermost last (builtins.rs ▸ any_all).
    pub it: Vec<Val>,
    /// Each `edits N` map's log by asset index, kept for the program's
    /// life (edits.rs).
    pub edit_logs: std::collections::BTreeMap<usize, crate::edits::EditLog>,
    /// The camera streamer of the scene's map, when it is wider than the
    /// screen (stream.rs).
    pub stream: Option<crate::stream::Stream>,
    /// The scene's `sprites cycle` state and its last order (cycle.rs),
    /// reset at each scene start. Never traced yet.
    pub cycling: crate::cycle::Cycling,
    /// Each canvas's pixels, dirty marks and trickle cursor, as the
    /// model's list orders them (canvas.rs).
    pub canvases: Vec<crate::canvas::Pixels>,
    /// A `goto` started the scene in this tick's phase 5, so this tick's
    /// phase 6 holds its canvases back: they first trickle in its first
    /// tick (canvas.rs). Set and taken within one tick, so never traced.
    pub canvas_held: bool,
    /// The background tile animation's runner for the scene that ticks and
    /// the scene waiting to (animtiles.rs).
    pub anim: crate::animtiles::Anim,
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
        if r.epoch != self.epoch {
            return Ok(None);
        }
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
            epoch: self.epoch,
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

    /// The cells map `a` (whose data is `m`) holds now: its shadow, once
    /// written or loaded, else its data.
    pub fn grid<'m>(
        &'m self,
        a: ldh_ir::ast::AssetId,
        m: &'m ldh_ir::ast::MapData,
    ) -> &'m crate::assets::Grid {
        match self.maps.get(a.index()).and_then(Option::as_ref) {
            Some(g) => g,
            None => &m.rows,
        }
    }

    /// Whether what is written now lands by a display-off flush,
    /// unbudgeted: in tick 0, a `goto`'s tick and its new scene's first, a
    /// cut's armed tick and a cut's body (04 §7 ▸ Scene start; cut.rs).
    pub fn flushed(&self) -> bool {
        self.in_cut_body || self.flush_through.is_some_and(|t| self.ticks <= t)
    }

    /// Whether trail `label` of `owner` is frozen now: a suspension is in
    /// force, this is not its issuer, and one of its levels freezes the
    /// owner (04 ▸ 5).
    pub fn frozen(&self, owner: OwnerId, label: TrailLabel) -> bool {
        if self
            .fade_in
            .is_some_and(|(from, until)| (from..until).contains(&self.ticks))
        {
            return true;
        }
        self.suspension.as_ref().is_some_and(|s| {
            s.issuer != (owner, label) && s.levels.iter().any(|l| freezes(l, owner, &self.groups))
        })
    }

    /// Whether `owner` may run or be entered now: the scene, or an actor
    /// live and not killed this tick. A slot reserved this tick, a recycled
    /// slot's new member among them, is passed over by the walk, `emit` and
    /// phase 4 until phase 5 (04 ▸ 3).
    pub fn runs(&self, owner: OwnerId) -> bool {
        match owner {
            OwnerId::Scene => true,
            OwnerId::Actor { .. } => self.actor(owner).is_some_and(|a| a.live && !a.killed),
        }
    }

    /// Trail `me` reaches a `suspend` of `which`: whether it issues now. It
    /// does when none is in force, or when its own is, which the new level
    /// joins (nested suspensions union); otherwise the one in force came
    /// first and `me` waits for it to end (04 ▸ 5; whether a named one
    /// waits too is open question 429's open part, and here it does).
    pub fn issue(&mut self, me: (OwnerId, TrailLabel), which: &'a Suspended) -> bool {
        match &mut self.suspension {
            None => {
                self.suspension = Some(Suspension {
                    issuer: me,
                    levels: vec![which],
                    left: Vec::new(),
                });
                true
            }
            Some(s) if s.issuer == me => {
                s.levels.push(which);
                true
            }
            Some(_) => false,
        }
    }

    /// Trail `me` has left its `suspend` body of `which`: that level ends,
    /// whichever level it is (two branches of one `race` are one trail, so
    /// nest, and either may end first), and the suspension ends with the
    /// last.
    pub fn release(&mut self, me: (OwnerId, TrailLabel), which: &'a Suspended) {
        self.with_levels(me, |s| remove_level(&mut s.levels, which));
    }

    /// An abort has left trail `me`'s `suspend` body of `which`; the level
    /// stays in force until [`World::commit`].
    pub fn leave(&mut self, me: (OwnerId, TrailLabel), which: &'a Suspended) {
        self.with_levels(me, |s| s.left.push(which));
    }

    /// The last `n` levels trail `me`'s aborts left end: the abort did not
    /// stop the trail.
    pub fn commit(&mut self, me: (OwnerId, TrailLabel), n: u32) {
        self.with_levels(me, |s| {
            for _ in 0..n {
                if let Some(which) = s.left.pop() {
                    remove_level(&mut s.levels, which);
                }
            }
        });
    }

    /// Runs `f` on the suspension `me` issued, if it is in force, and ends
    /// it once no level is left.
    fn with_levels(&mut self, me: (OwnerId, TrailLabel), f: impl FnOnce(&mut Suspension<'a>)) {
        if let Some(s) = &mut self.suspension
            && s.issuer == me
        {
            f(s);
            if s.levels.is_empty() {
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
