//! Where a call stands, recorded in local.rs's one walk: its position (the
//! rule of where a proc may be called), its innermost statement, whether
//! it runs only conditionally within that statement, and what the
//! statement evaluates before it. The D-PROC-IN-EXPRESSION hoist reads
//! these to know whether moving the call to the line before changes when,
//! whether, or in what order anything runs.

use ldh_syntax::ast::Node;

use super::calls::{Call, Callee};
use super::facts::{Device, Effects, Target};

/// Where a call stands in its statement (03 ▸ Where a proc may be called).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallPos {
    /// A statement, or the whole value of a `let`, `var` or assignment.
    Whole,
    /// The whole expression of an arm of a `match` statement, which counts
    /// as a statement for a proc (rulings ▸ Twenty-sixth round 8), but
    /// where `await` cannot stand, since an arm's expression is an
    /// expression (02 ▸ Notes on the grammar).
    Arm,
    /// Inside a larger expression.
    Inner,
}

impl CallPos {
    /// Whether a proc may be called here: the one predicate behind
    /// D-PROC-IN-EXPRESSION and D-FN-IMPURE's fixability.
    pub fn proc_may_stand(self) -> bool {
        self != CallPos::Inner
    }
}

/// What a statement's expressions do, in evaluation (source) order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// A read of a place beyond the body's locals.
    Read(Target),
    /// A read of a local or parameter, which a call can write only through
    /// a parameter.
    ReadLocal,
    /// A built-in's write.
    Write(Target),
    /// The call at this index of the body's calls.
    Call(usize),
    /// Something whose effects the checker does not know.
    Unknown,
}

/// A statement of the body, with what its expressions do. The statement's
/// own effect (an assignment's write, a `text`'s drawing) is not an event:
/// it happens after its expressions are evaluated.
pub(crate) struct StmtSite<'a> {
    pub node: Node<'a>,
    pub events: Vec<Event>,
}

/// A call's place in its statement.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Site {
    /// The innermost statement's index in the body's statement sites.
    pub stmt: Option<usize>,
    /// Runs only conditionally, or more than once, within the statement:
    /// under `&&` or `||`, in an if-expression, a match arm or guard, a
    /// `while` or `wait` condition, or an `else if` condition.
    pub cond: bool,
    /// How many of the statement's events come before the call.
    pub before: usize,
}

/// A callee's known effects: its writes and reads, and whether they are
/// all of them.
struct Known<'e> {
    writes: Vec<&'e Target>,
    reads: Vec<&'e Target>,
    complete: bool,
}

const RANDOM: Target = Target::Device(Device::Random);

fn known<'e>(call: &Call<'_>, callable: &impl Fn(&str) -> Option<&'e Effects>) -> Known<'e> {
    match call.callee {
        Callee::User(_) => match callable(call.name) {
            Some(e) => Known {
                writes: e.writes.iter().map(|(t, _)| t).collect(),
                reads: e.reads.iter().collect(),
                complete: e.complete,
            },
            None => Known {
                writes: Vec::new(),
                reads: Vec::new(),
                complete: false,
            },
        },
        // A built-in's writes are the statement's Write events; `rand` is
        // the one a hoist moves.
        Callee::Builtin if call.name == "rand" => Known {
            writes: vec![&RANDOM],
            reads: Vec::new(),
            complete: true,
        },
        Callee::Builtin => Known {
            writes: Vec::new(),
            reads: Vec::new(),
            complete: true,
        },
        Callee::Unknown => Known {
            writes: Vec::new(),
            reads: Vec::new(),
            complete: false,
        },
    }
}

/// Whether running `call` before the rest of its statement (`events`
/// before it, of which `calls` are the body's calls) could change what the
/// statement computes or does: something before it reads what it writes,
/// writes what it reads or writes, or has effects the checker cannot see.
pub(crate) fn reorders<'e>(
    call: &Call<'_>,
    before: &[Event],
    calls: &[Call<'_>],
    callable: impl Fn(&str) -> Option<&'e Effects>,
) -> bool {
    if before.is_empty() {
        return false;
    }
    let p = known(call, &callable);
    if !p.complete {
        return true;
    }
    let writes_param = |w: &[&Target]| w.iter().any(|t| matches!(t, Target::Param(_)));
    let p_writes_param = writes_param(&p.writes);
    before.iter().any(|e| match e {
        Event::Read(t) => p.writes.contains(&t),
        // A local reaches a callee only as an argument, which it may write
        // through a parameter.
        Event::ReadLocal => p_writes_param,
        Event::Write(t) => p.writes.contains(&t) || p.reads.contains(&t),
        Event::Call(i) => {
            let c = known(&calls[*i], &callable);
            !c.complete
                || writes_param(&c.writes)
                || c.writes
                    .iter()
                    .any(|t| p.writes.contains(t) || p.reads.contains(t))
                || c.reads.iter().any(|t| p.writes.contains(t))
        }
        Event::Unknown => true,
    })
}
