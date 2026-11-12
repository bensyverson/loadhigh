//! Where a call stands, recorded in local.rs's one walk: its position (the
//! rule of where a proc may be called), its innermost statement, whether
//! it runs only conditionally within that statement, and what the
//! statement evaluates before it. The D-PROC-IN-EXPRESSION hoist reads
//! these to know whether moving the call to the line before changes when,
//! whether, or in what order anything runs.

use ldh_syntax::ast::Node;

use super::facts::Target;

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

/// What a statement's expressions do, in evaluation order: source order,
/// except that a call's event follows its arguments'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// A read of a place beyond the body's locals.
    Read(Target),
    /// A read of a local or by-value parameter, by name, which a call can
    /// write only when passed it as `&name`.
    ReadLocal(String),
    /// A write by a built-in, or by a call through an `inout` argument.
    Write(Target),
    /// A call's write of a local passed to it as `&name`.
    WriteLocal(String),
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
    /// in a branch of an if-expression, the right operand of `&&` or `||`,
    /// a match arm or guard, a `while` or `wait until` condition, an `else
    /// if` condition, the predicate of `any` or `all`, the arguments of a
    /// `spawn`, or a handler's `when` condition.
    pub cond: bool,
    /// The byte range of the template hole the call is in, if any: the
    /// expression its D-PROC-IN-EXPRESSION quotes, and never fixable.
    pub hole: Option<(usize, usize)>,
    /// The index of the statement's first event in the call's arguments:
    /// the events before it run before the call and everything in it.
    pub start: usize,
    /// The index of the call's own event, after its arguments'.
    pub end: usize,
}
