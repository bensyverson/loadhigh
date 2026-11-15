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

use std::collections::{HashMap, HashSet};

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
            }),
        }
    }
}

/// One body's effects, its callees' included. The call graph is meant to
/// be acyclic (D-RECURSION); the members of a cycle share the cycle's
/// writes and reads and are `Timed` and incomplete, whatever order the
/// bodies are declared in (closure.rs).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Effects {
    /// Each target written, with the node of its first write in this body
    /// (or of the call that reaches a callee's write), in source order.
    pub writes: Vec<(Target, NodeKey)>,
    /// Each target read, in first-read order.
    pub reads: Vec<Target>,
    /// An upper bound (the module's contract), complete or not.
    pub waits: Waits,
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
    pub fn writes_target(&self, t: &Target) -> bool {
        self.writes.iter().any(|(w, _)| w == t)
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
