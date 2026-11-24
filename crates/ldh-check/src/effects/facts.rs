//! The effect facts the checker computes for every body (03 ▸ Callables):
//! what it writes, what it reads, and whether and how it waits. The
//! interpreter and the backend read them from [`crate::CheckedProgram`].
//!
//! **The contract: `waits` is an upper bound; `writes` and `reads` are a
//! lower bound.** The backend sizes each trail record from [`Waits`] and
//! the lowering asserts it (06 ▸ Trails), so `waits` is never lower than
//! what the body can do, even where the facts are incomplete: an awaited
//! callee whose facts are unknown (a member of a `std` module ldh-std does
//! not embed, a provisional name) is `Timed`, since `await` proves a task;
//! a call of one that is not awaited
//! adds nothing, since only a task waits and a task must be awaited; a
//! task called without `await` keeps its waits (D-TASK-WITHOUT-AWAIT); a
//! body on a cycle, or calling into one, is `Timed` (D-RECURSION rejects
//! the program, but its facts stay safe). `writes` and `reads` hold what
//! the checker can see, and [`Effects::complete`] says whether that is all
//! of it, for the rules that need an effect's absence.
//!
//! A second fact set splits the same accesses by whether they are made
//! through one of the callable's actor or pool parameters
//! ([`Effects::foreign_writes`], [`Effects::writes_through`]; question 272
//! (2)), so an actor argument is judged against what the callee reaches
//! otherwise (by_value.rs ▸ actor_overlap).

use std::collections::{HashMap, HashSet};

use super::closed::Closed;
use crate::program::NodeKey;

/// Whether, and how, a body can wait: the three-valued fact that decides a
/// trail's shape (06 ▸ Trails). A body that never waits has no trail
/// record; one whose waits are all untimed (`wait until`, `wait press`,
/// `yield`, …) has a 2-byte `{ resume }`; one that can wait a counted
/// number of ticks (`wait N`, `every N`, `cut`, an awaited `say`,
/// `dialog`, `menu` or `fade`) has a
/// 4-byte `{ timer, resume }`; `text` in a variable font draws over counted
/// ticks too (04 §7 ▸ Fonts in text), so it is `Timed`. Ordered, so the
/// join of two facts is their maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Waits {
    #[default]
    Never,
    Untimed,
    Timed,
}

/// State the language keeps outside any declared field, which statements
/// and built-ins write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Device {
    /// `play`.
    Sound,
    /// `music`.
    Music,
    /// The background and window: `text`, `settile`, `blit`, `clear`,
    /// `center`, `fade` and the message built-ins.
    Background,
    /// The actor slots: `spawn` and `kill`.
    Actors,
    /// `emit`.
    Events,
    /// `goto`, which changes the scene.
    Scene,
    /// A random stream, which `rand` advances.
    Random,
    /// The save slots: `save` and `restore`.
    Save,
    /// The camera.
    Camera,
    /// A canvas's pixels: its drawing built-ins write them, `ink_at` and
    /// `extent` read them (03 ▸ A canvas). One target for every canvas,
    /// since a handle passed in names whichever canvas its caller chose.
    Canvas,
}

/// A named stream's `bag.reseed(n)`, which sets its state: a built-in that
/// writes the random device, as `rand` does, and is no global name (04 ▸
/// 6, `rand` streams, Revision 1554).
pub(crate) const RESEED: &str = "reseed";

/// The state built-in `name` reads whatever its arguments, in the order
/// its effects record them (local_calls.rs ▸ builtin). One list, so a
/// top-level `let` that calls the built-in itself is judged as one that
/// calls a `fn` that does (const_let/reads/walk.rs; review rv262 F3).
/// `save`'s reads of the saved state depend on the program and are left
/// to its effects.
pub fn builtin_reads(name: &str) -> &'static [Device] {
    match name {
        // A line's scroll is what the screen shows there.
        "tile_at" | "props_at" | "shown" | "scroll_x_at" | "scroll_y_at" | "show_at" => {
            &[Device::Background]
        }
        "played" => &[Device::Sound, Device::Music],
        "has_save" | "restore" => &[Device::Save],
        n if crate::builtins::CANVAS_READS.contains(&n) => &[Device::Canvas],
        _ => &[],
    }
}

/// A place a body writes or reads beyond its own locals, spelled one way
/// however the source names it (storage.rs): a scene's field is `Field`
/// whether named bare in the scene or as `Play.hits`, and an actor's field
/// is `Field` with its kind whether named bare, through `self`, or through
/// any reference to the actor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// A program-wide `var`.
    Global(String),
    /// A field of a scene, or of an actor of a kind (any actor of it):
    /// `Play.hits`, `Ball.pos` (the root protocol's `pos`, `frame`, …
    /// included).
    Field { owner: String, field: String },
    /// A field of an actor conforming to a protocol, reached through a
    /// reference typed by the protocol: the field of any conforming kind.
    ProtocolField { protocol: String, field: String },
    /// The caller's storage behind an `inout` parameter of the enclosing
    /// callable. A callee's parameter writes are not carried to its
    /// callers' facts: each caller writes the place it passes (`&place`)
    /// at the call.
    Param(String),
    /// State the language keeps.
    Device(Device),
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Global(n) | Target::Param(n) => f.write_str(n),
            Target::Field { owner, field } => write!(f, "{owner}.{field}"),
            Target::ProtocolField { protocol, field } => write!(f, "{protocol}.{field}"),
            Target::Device(d) => f.write_str(match d {
                Device::Sound => "sound",
                Device::Music => "music",
                Device::Background => "background",
                Device::Actors => "actor slots",
                Device::Events => "events",
                Device::Scene => "scene",
                Device::Random => "random stream",
                Device::Save => "save slots",
                Device::Camera => "camera",
                Device::Canvas => "canvas",
            }),
        }
    }
}

/// One body's effects, its callees' included. The call graph is meant to
/// be acyclic (D-RECURSION); the members of a cycle share the cycle's
/// writes and reads and are `Timed` and incomplete, whatever order the
/// bodies are declared in (closure.rs). The writes and reads are shared
/// with the callers' facts rather than copied into each (closed.rs), so
/// they are read through [`Effects::writes`] and [`Effects::reads`].
#[derive(Clone, Default)]
pub struct Effects {
    /// Each target written and read: a write with the node of its first
    /// write in this body (or of the call that reaches a callee's write),
    /// in source order; a read in first-read order.
    pub(crate) closed: Closed,
    /// The second fact set (question 272 (2)): the writes and reads not
    /// made through one of the callable's actor or pool parameters, read
    /// as `closed` is. A callee's access through its parameter is, at the
    /// call, an access through the argument: through the caller's own
    /// parameter when the argument reaches one, else in this set. Every
    /// access of a body with no such parameter is here.
    pub(crate) foreign: Closed,
    /// The accesses made through each of the callable's actor or pool
    /// parameters, by name, its callees' through the arguments it passes
    /// them included.
    pub(crate) through: Vec<(String, Closed)>,
    /// An upper bound (the module's contract), complete or not.
    pub waits: Waits,
    /// Whether every wait behind `waits` is a variable-font `text`'s, its
    /// own or reached through a call: such a wait is
    /// D-VARIABLE-FONT-NO-WAIT's where it stands, so a caller's
    /// D-PROC-WAITS does not report it again (review rv233 F3). True when
    /// `waits` is `Never`.
    pub waits_by_text: bool,
    /// False when a callee's facts are unknown (a member of a `std` module
    /// ldh-std does not embed, or a name the checker does not type yet),
    /// the body reads or writes a
    /// place storage.rs cannot name (a field of a value of unknown type,
    /// which may be an actor reference), or the body is on a cycle:
    /// `writes` and `reads` are then a lower bound, and a rule that needs
    /// the absence of an effect does not fire.
    pub complete: bool,
    /// Each of the callable's own `inout` parameters it writes through, by
    /// name: an assignment through it (a field or element of it included),
    /// a method that changes it, or `&` passing it on to a parameter its
    /// callee writes through, recursion included (D-EXCLUSIVITY's third
    /// wording needs the write; question 524). A pass to a callee whose
    /// parameters or facts are unknown counts as a write.
    pub param_writes: Vec<String>,
}

impl Effects {
    /// Each target written, with the node of its first write in this body
    /// (or of the call that reaches a callee's write), in source order.
    /// The first read builds each callee's list, once (closed.rs), so a
    /// rule asks it only where the language has it ask (an `inout`
    /// argument, a hoist, a `finally`).
    pub fn writes(&self) -> impl Iterator<Item = (&Target, NodeKey)> {
        self.closed.writes()
    }

    /// Each target read, in first-read order.
    pub fn reads(&self) -> impl Iterator<Item = &Target> {
        self.closed.reads()
    }

    pub fn writes_target(&self, t: &Target) -> bool {
        self.writes().any(|(w, _)| w == t)
    }

    /// Whether the body writes anything but its own `inout` parameters,
    /// in constant time.
    pub fn writes_beyond_params(&self) -> bool {
        self.closed.writes_beyond_params()
    }

    /// The writes not made through an actor or pool parameter (the second
    /// fact set), as [`Effects::writes`] gives them.
    pub fn foreign_writes(&self) -> impl Iterator<Item = (&Target, NodeKey)> {
        self.foreign.writes()
    }

    /// The reads not made through an actor or pool parameter.
    pub fn foreign_reads(&self) -> impl Iterator<Item = &Target> {
        self.foreign.reads()
    }

    /// [`Effects::foreign_writes`] of actors' fields alone, skipping each
    /// callee that writes none (closed.rs ▸ Closed::field_writes).
    pub(crate) fn foreign_field_writes(&self) -> impl Iterator<Item = &Target> {
        self.foreign.field_writes()
    }

    /// [`Effects::foreign_reads`] of actors' fields alone.
    pub(crate) fn foreign_field_reads(&self) -> impl Iterator<Item = &Target> {
        self.foreign.field_reads()
    }

    /// The writes made through actor or pool parameter `param`, nothing
    /// for any other name.
    pub fn writes_through(&self, param: &str) -> impl Iterator<Item = (&Target, NodeKey)> {
        self.through_set(param).into_iter().flat_map(Closed::writes)
    }

    /// The reads made through actor or pool parameter `param`.
    pub fn reads_through(&self, param: &str) -> impl Iterator<Item = &Target> {
        self.through_set(param).into_iter().flat_map(Closed::reads)
    }

    /// Each actor or pool parameter some access is made through, by name.
    pub fn through_params(&self) -> impl Iterator<Item = &str> {
        self.through.iter().map(|(p, _)| p.as_str())
    }

    pub(crate) fn through_set(&self, param: &str) -> Option<&Closed> {
        self.through
            .iter()
            .find(|(p, _)| p == param)
            .map(|(_, s)| s)
    }
}

impl PartialEq for Effects {
    fn eq(&self, other: &Self) -> bool {
        let through = self.through_params().eq(other.through_params())
            && self.through_params().all(|p| {
                self.writes_through(p).eq(other.writes_through(p))
                    && self.reads_through(p).eq(other.reads_through(p))
            });
        self.waits == other.waits
            && self.waits_by_text == other.waits_by_text
            && self.complete == other.complete
            && self.param_writes == other.param_writes
            && self.writes().eq(other.writes())
            && self.reads().eq(other.reads())
            && self.foreign_writes().eq(other.foreign_writes())
            && self.foreign_reads().eq(other.foreign_reads())
            && through
    }
}

impl Eq for Effects {}

impl std::fmt::Debug for Effects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Effects")
            .field("writes", &self.writes().collect::<Vec<_>>())
            .field("reads", &self.reads().collect::<Vec<_>>())
            .field("waits", &self.waits)
            .field("waits_by_text", &self.waits_by_text)
            .field("complete", &self.complete)
            .field("param_writes", &self.param_writes)
            .finish()
    }
}

/// The effect facts of every body in the program.
#[derive(Debug, Default)]
pub struct EffectFacts {
    /// Keyed by the body's node: a callable's item, an actor's or scene's
    /// item (for its script), or a handler.
    pub bodies: HashMap<NodeKey, Effects>,
    /// Each callable's item node, by name.
    pub callables: HashMap<String, NodeKey>,
    /// Each actor's or scene's item node, by name.
    pub owners: HashMap<String, NodeKey>,
    /// Each owner's handlers' nodes, in source order.
    pub handlers: HashMap<String, Vec<NodeKey>>,
    /// Every node where a body can wait (wait_nodes.rs), for the rules that
    /// end something at a wait.
    pub(crate) wait_nodes: HashSet<NodeKey>,
    /// Every call and `emit` that may stop the trail it runs on (stops.rs),
    /// a way out of a `race` or `par` around it.
    pub(crate) stop_nodes: HashSet<NodeKey>,
    /// Each call of a declared callable that runs whenever its statement
    /// does, to the callee's item (call_order.rs): a call that ends its
    /// caller's path where the callee cannot return (question 983 (b)).
    pub(crate) whole_calls: HashMap<NodeKey, NodeKey>,
    /// Every declared callable's item, each callee before its callers
    /// (call_order.rs), the order the flow walk judges them in.
    pub(crate) callees_first: Vec<NodeKey>,
    /// Every use of a non-optional reference held across a wait that can
    /// kill it (held.rs), where D-NEVER-NONE must not say it exists.
    pub(crate) stale_refs: HashSet<NodeKey>,
    /// Each kind some `kill` can kill (refwait.rs ▸ killable), whose
    /// narrowing a wait ends (question 282).
    pub(crate) killable: HashSet<String>,
    /// Each argument bound to an `inout` parameter without `&` whose place
    /// the callee writes otherwise, or reads while writing through that
    /// parameter, with that write or read
    /// (by_value.rs ▸ lent_overlaps): D-INOUT-UNMARKED's fix is withheld
    /// there.
    pub(crate) lent_overlaps: HashMap<SourceRange, super::Lent>,
}

/// Where a node stands in the program's sources: its file's index and its
/// byte range, which the elaborator's origins share with the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SourceRange {
    pub file: usize,
    pub start: usize,
    pub end: usize,
}

impl SourceRange {
    pub(crate) fn of(file: usize, node: ldh_syntax::ast::Node<'_>) -> Self {
        let (start, end) = node.range();
        SourceRange { file, start, end }
    }
}

impl EffectFacts {
    /// The facts of the callable `name`.
    pub fn callable(&self, name: &str) -> Option<&Effects> {
        self.bodies.get(self.callables.get(name)?)
    }

    /// The facts of the script of actor or scene `owner`.
    pub fn script(&self, owner: &str) -> Option<&Effects> {
        self.bodies.get(self.owners.get(owner)?)
    }

    /// The facts of each handler of actor or scene `owner`, in source order.
    pub fn handlers(&self, owner: &str) -> Vec<&Effects> {
        self.handlers
            .get(owner)
            .into_iter()
            .flatten()
            .filter_map(|k| self.bodies.get(k))
            .collect()
    }
}
