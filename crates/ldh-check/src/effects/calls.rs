//! The calls a body makes, and what each can add to the body's waits.

use ldh_syntax::ast::Node;

use super::facts::Waits;
use super::local::Local;
use super::site::{CallPos, Site};
use crate::symbols::Def;

/// What a call's callee is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Callee {
    /// A declared `fn`, `proc` or `task`: the program's own, or an embedded
    /// std module's.
    User(Def),
    /// A callable the language supplies.
    Builtin,
    /// A ring's writing method (`hist.pop()`, 03 ▸ ring) called as an
    /// expression, recorded for its site: it stands where a proc may
    /// (question 415). Its write is the walk's (local_methods.rs), within
    /// the call's events; its name is the method's, which names no
    /// declared callable's facts.
    Ring,
    /// A member of a `std` module ldh-std does not embed, or a name the
    /// checker does not type yet.
    Unknown,
    /// A default a construction leaves out, which it runs (03 ▸ Records;
    /// question 558 (b)): the default's body, by its index among the
    /// bodies (body.rs ▸ default_bodies). Recorded at the construction,
    /// after any call it makes of a callable whose parameter it leaves
    /// out; its name is the declaration's, never a callable's.
    Default(usize),
}

/// The body call `c` runs, when the program declares it: a declared
/// callable's, by name in `index`, or a left-out default's.
pub(crate) fn callee_body(
    c: &Call<'_>,
    index: &std::collections::HashMap<&str, usize>,
) -> Option<usize> {
    match c.callee {
        Callee::User(_) => index.get(c.name).copied(),
        Callee::Default(j) => Some(j),
        _ => None,
    }
}

/// A call in a body.
#[derive(Clone, Copy)]
pub(crate) struct Call<'a> {
    /// The callee's name: an embedded std member's qualified
    /// (`platformer.step`); for a member of a module not embedded
    /// (`grid.slide`), the module's.
    pub name: &'a str,
    pub callee: Callee,
    /// The call: a call statement, a call expression or a wait form.
    pub node: Node<'a>,
    /// The `await` keyword, when the call is awaited.
    pub await_kw: Option<(usize, usize)>,
    /// Where the call stands: a statement or whole right-hand side, a
    /// match arm's whole expression, or inside an expression.
    pub pos: CallPos,
    /// The call's statement and what runs before it there.
    pub site: Site,
}

/// The most a call can add to its caller's waits, given its declared
/// callee's closed waits: the upper bound of facts.rs's contract.
///
/// A declared callee gives its own waits, awaited or not (a task called
/// bare is D-TASK-WITHOUT-AWAIT, and its waits are kept, not discarded). A
/// built-in gives none here: the ones that wait are the awaited `say`,
/// `dialog`, `menu` and `fade`, which local.rs records as primitive waits.
/// An unknown callee awaited is Timed, since `await` proves a task and its
/// waits are not known; not awaited it cannot wait, since only a task
/// waits and a task must be awaited.
pub(crate) fn call_waits(call: &Call<'_>, callee: Option<Waits>) -> Waits {
    match call.callee {
        Callee::User(_) | Callee::Default(_) => callee.unwrap_or(Waits::Timed),
        Callee::Builtin | Callee::Ring => Waits::Never,
        Callee::Unknown if call.await_kw.is_some() => Waits::Timed,
        Callee::Unknown => Waits::Never,
    }
}

/// The most the await form `w` (a `WaitExpr`) can wait, given each
/// declared callable's closed waits. The CFG checks and D-REF-ACROSS-WAIT
/// read awaits through this, so they and the facts agree.
pub(crate) fn await_waits(
    local: &Local<'_>,
    w: Node<'_>,
    callable: impl Fn(&str) -> Option<Waits>,
) -> Waits {
    match local
        .awaited
        .get(&super::walk::id(w))
        .map(|&i| &local.calls[i])
    {
        Some(c) => call_waits(c, callable(c.name)),
        // `await say`, `dialog`, `menu` and `fade`, which count ticks
        // (rulings ▸ Twenty-fifth round 8), and anything unrecorded, which
        // takes the safe side.
        None => Waits::Timed,
    }
}
