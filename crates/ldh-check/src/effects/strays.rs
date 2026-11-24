//! Calls no body holds: a raster band's value, a top-level `var`'s or
//! `let`'s start, a test, a scene's map index, a legend spawn's argument
//! and a scene's field default.
//!
//! `body.rs ▸ bodies` makes a body of a callable, an owner's script and a
//! handler only, and `starts.rs ▸ collect` makes a `Default` body of an
//! actor's field default and of a record's, payload's or parameter's
//! default, never of a scene's field default, so these calls are in no
//! `Local` and in no `calls_by_callee` list. A rule that needs **every**
//! call of a callable reads them here: D-VARIABLE-FONT-NO-WAIT's proc half
//! (`fontwait.rs ▸ can_be_a_proc`), its proc remedy, and D-PROC-WAITS's
//! (`proc_task.rs ▸ calls_that_cannot_await`), and the fixes of
//! D-TASK-NEVER-WAITS (never_waits.rs) and D-FN-IMPURE (callables.rs).
//!
//! None of these places may await, so a call there withholds each task fix.
//! Whether it may stand as a proc's depends on where in the place it
//! stands: a test's statement or whole right-hand side, and a scene's field
//! default as its whole value (question 413; `decl_calls.rs ▸
//! stands_whole`), may hold one, and an expression in either may not
//! (review rv240 F1 and F3). A band, a top-level `var`'s or `let`'s start,
//! a scene's map index and a legend spawn's argument refuse one at any
//! position (`decl_calls.rs`).
//!
//! The roots are the ones D-PROC-IN-EXPRESSION already judges where no body
//! stands (`decl_calls.rs`), a test's statements, and a top-level `let`,
//! which is `ItemKind::Const`. A test's calls are read off its walk as a
//! body (body.rs ▸ tests; local.rs), where D-PROC-IN-EXPRESSION and
//! D-AWAIT-NOT-TASK judge them too (callables.rs ▸ check_tests), so both
//! read one record of where each call stands.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node, Place};

use super::calls::Callee;
use super::local::Local;
use super::names;
use super::site::CallPos;
use crate::decl_calls::scene_start_exprs;
use crate::program::CheckedProgram;
use crate::symbols::Def;

/// Where a call no body holds stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Root {
    /// A raster band's value.
    Band,
    /// A top-level `var`'s start.
    Global,
    /// A top-level `let`'s start, which is evaluated at compile time.
    Let,
    /// A test statement.
    Test,
    /// A scene's `map LEVELS[i]` index.
    MapIndex,
    /// A map legend spawn's argument.
    Legend,
    /// A scene's field default.
    SceneField,
}

/// A call no body holds: where it stands, and where in that place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stray {
    root: Root,
    /// The call's position: whole where a proc may stand (a statement or a
    /// whole right-hand side), inside an expression otherwise (site.rs ▸
    /// CallPos).
    pos: CallPos,
}

impl Stray {
    /// Whether a proc may be called where the call stands: a test's
    /// statement or whole right-hand side and a scene's field default's
    /// whole value may hold one; every other place refuses one at any
    /// position, and an expression in either refuses one.
    pub(crate) fn proc_may_stand(self) -> bool {
        matches!(self.root, Root::Test | Root::SceneField) && self.pos.proc_may_stand()
    }

    /// How a diagnostic names it: `the call stands in …`.
    pub(crate) fn place(self) -> &'static str {
        match (self.root, self.proc_may_stand()) {
            (Root::Band, _) => "a raster band",
            (Root::Global, _) => "a top-level `var`'s start",
            (Root::Let, _) => "a top-level `let`'s start",
            // A test may draw, and its statement or whole right-hand side
            // may be a proc's; only an expression in it may not (rv240 F3).
            (Root::Test, true) => "a test",
            (Root::Test, false) => "a test's expression",
            (Root::MapIndex, _) => "a scene's map index",
            (Root::Legend, _) => "a legend spawn's argument",
            (Root::SceneField, _) => "a scene's field default",
        }
    }

    /// How a remedy names the move out of it.
    pub(crate) fn out_of(self) -> &'static str {
        match self.root {
            Root::Band => "out of the raster band",
            Root::Global => "off a top-level `var`'s start",
            Root::Let => "off a top-level `let`'s start",
            Root::Test => "out of the test",
            Root::MapIndex => "out of the scene's map index",
            Root::Legend => "out of the legend spawn's argument",
            Root::SceneField => "out of the scene's field default",
        }
    }
}

/// Each declared callable's calls that stand in no body, by name, each shape
/// once. A test's are read off its walk as a body (`tests`, body.rs ▸
/// tests), the one record of where each of its calls stands that
/// D-PROC-IN-EXPRESSION reads there too, so a withheld conversion and the
/// refusal it foresees cannot disagree (review rv242 F3).
pub(crate) fn by_callee<'a>(
    program: &CheckedProgram<'a>,
    tests: &[Local<'a>],
) -> HashMap<&'a str, Vec<Stray>> {
    let mut out: HashMap<&'a str, Vec<Stray>> = HashMap::new();
    for c in tests.iter().flat_map(|l| &l.calls) {
        if program.symbols.callables.contains_key(c.name)
            && matches!(c.callee, Callee::User(Def::Fn | Def::Proc | Def::Task))
        {
            note(&mut out, c.name, Root::Test, c.pos);
        }
    }
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let whole = || Node::new(item.syntax(), item.source_text());
            match item.kind {
                ItemKind::Raster => walk(program, file, Root::Band, whole(), &mut out),
                // A top-level `let` is `const` in the grammar.
                ItemKind::Var | ItemKind::Const => {
                    let root = if item.kind == ItemKind::Var {
                        Root::Global
                    } else {
                        Root::Let
                    };
                    if let Some(init) = start(&item) {
                        walk(program, file, root, init, &mut out);
                    }
                }
                ItemKind::Scene | ItemKind::Map => {
                    let root = if item.kind == ItemKind::Scene {
                        Root::MapIndex
                    } else {
                        Root::Legend
                    };
                    for (_, e) in scene_start_exprs(&item) {
                        walk(program, file, root, e, &mut out);
                    }
                    if item.kind == ItemKind::Scene {
                        for f in item.fields() {
                            if let Some(d) = f.default() {
                                walk(program, file, Root::SceneField, d.syntax(), &mut out);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Records a call of `name` at `root`, in position `pos`, once per shape.
fn note<'a>(out: &mut HashMap<&'a str, Vec<Stray>>, name: &'a str, root: Root, pos: CallPos) {
    let stray = Stray { root, pos };
    let seen = out.entry(name).or_default();
    if !seen.contains(&stray) {
        seen.push(stray);
    }
}

/// A top-level `var`'s or `let`'s initializer.
fn start<'a>(item: &Item<'a>) -> Option<Node<'a>> {
    item.binding()?.init().map(|e| e.syntax())
}

/// Records each call in `expr` that names a declared callable, at `root`,
/// with the position it stands in.
fn walk<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    root: Root,
    expr: Node<'a>,
    out: &mut HashMap<&'a str, Vec<Stray>>,
) {
    // The node, the position of the expression it is, and whether it heads
    // the chain left of a `??` (local_chain.rs ▸ coalesce).
    let mut stack: Vec<(Node<'a>, CallPos, bool)> = vec![(expr, CallPos::Whole, false)];
    while let Some((n, pos, head)) = stack.pop() {
        if let Some((name, at)) = callee_of(n)
            // Only the program's own callables are keyed by a bare name; a
            // std module's member is keyed by its qualified name.
            && program.symbols.callables.contains_key(name)
            && matches!(
                names::callee_of(program, file, at, name),
                Callee::User(Def::Fn | Def::Proc | Def::Task)
            )
        {
            note(out, name, root, pos);
        }
        let at = stack.len();
        let last = n.children().count().saturating_sub(1);
        for (i, c) in n.children().enumerate() {
            let (p, h) = match n.kind() {
                // A block's statements, and a `let`'s or `var`'s value,
                // stand whole; an assignment's right-hand side does and
                // its place does not (local.rs ▸ visit).
                NodeKind::Block => (CallPos::Whole, false),
                NodeKind::LetStmt | NodeKind::VarStmt => (CallPos::Whole, false),
                NodeKind::Assign if c.kind() != NodeKind::Place => (CallPos::Whole, false),
                // The head of a whole expression's `??` chain is that
                // expression's position (local_chain.rs; `stands_whole`).
                NodeKind::CoalesceExpr if i == 0 && pos == CallPos::Whole => (CallPos::Whole, true),
                NodeKind::FieldExpr | NodeKind::OptFieldExpr | NodeKind::IndexExpr
                    if i == 0 && head =>
                {
                    (CallPos::Whole, true)
                }
                // A match arm's whole expression stands as a statement for a
                // proc (rulings ▸ Twenty-sixth round 8).
                NodeKind::Arm if i == last && i > 0 => (CallPos::Whole, false),
                _ => (CallPos::Inner, false),
            };
            stack.push((c, p, h));
        }
        stack[at..].reverse();
    }
}

/// The call `n` writes, when it names its callee bare: the name and the
/// node the checker records its resolution at. None for a member call, a
/// std module's or a method's, which is no callable of the program's.
fn callee_of<'a>(n: Node<'a>) -> Option<(&'a str, Node<'a>)> {
    match n.kind() {
        NodeKind::CallExpr => {
            let callee = n.children().next()?;
            if callee.kind() != NodeKind::NameRef {
                return None;
            }
            Some((callee.words().next()?.text, callee))
        }
        // `hurt()` as a statement, and `await hurt()`, in an
        // if-expression's block.
        NodeKind::CallStmt | NodeKind::AwaitStmt | NodeKind::AwaitExpr => {
            let place = match n.kind() {
                NodeKind::CallStmt => n.child(NodeKind::Place),
                _ => n.child(NodeKind::WaitExpr)?.child(NodeKind::Place),
            };
            let place = Place(place?);
            if !place.segments().is_empty() {
                return None;
            }
            let base = place.base()?;
            Some((base.text, place.0))
        }
        _ => None,
    }
}
