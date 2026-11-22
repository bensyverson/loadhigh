//! Calls no body holds: a raster band's value, a top-level `var`'s or
//! `let`'s start, a test statement, a scene's map index and a legend
//! spawn's argument.
//!
//! `body.rs ▸ bodies` makes a body of a callable, an owner's script and a
//! handler only, and `local.rs`'s walk reads a [`Body`](super::body::Body),
//! so these calls are in no `Local` and in no `calls_by_callee` list. A
//! rule that needs **every** call of a callable reads them here:
//! D-VARIABLE-FONT-NO-WAIT's proc half (`fontwait.rs ▸ can_be_a_proc`), its
//! proc remedy, and D-PROC-WAITS's (`proc_task.rs ▸
//! calls_that_cannot_await`). None of these places may await or stand as a
//! proc's, so a call there withholds each task fix and each half that
//! depends on the call standing in a body (review rv237 F1).
//!
//! The roots are the ones D-PROC-IN-EXPRESSION already judges where no body
//! stands (`decl_calls.rs`), a test's statements, and a top-level `let`,
//! which is `ItemKind::Const`.

use std::collections::HashMap;

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node, Place};

use super::calls::Callee;
use super::names;
use super::walk::preorder;
use crate::decl_calls::scene_start_exprs;
use crate::program::CheckedProgram;
use crate::symbols::Def;

/// Where a call no body holds stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Root {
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
}

impl Root {
    /// How a diagnostic names it: `the call stands in …`.
    pub(crate) fn place(self) -> &'static str {
        match self {
            Root::Band => "a raster band",
            Root::Global => "a top-level `var`'s start",
            Root::Let => "a top-level `let`'s start",
            Root::Test => "a test",
            Root::MapIndex => "a scene's map index",
            Root::Legend => "a legend spawn's argument",
        }
    }

    /// How a remedy names the move out of it.
    pub(crate) fn out_of(self) -> &'static str {
        match self {
            Root::Band => "out of the raster band",
            Root::Global => "off a top-level `var`'s start",
            Root::Let => "off a top-level `let`'s start",
            Root::Test => "out of the test",
            Root::MapIndex => "out of the scene's map index",
            Root::Legend => "out of the legend spawn's argument",
        }
    }
}

/// Each declared callable's calls that stand in no body, by name, each root
/// once.
pub(crate) fn by_callee<'a>(program: &CheckedProgram<'a>) -> HashMap<&'a str, Vec<Root>> {
    let mut out: HashMap<&'a str, Vec<Root>> = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let whole = || Node::new(item.syntax(), item.source_text());
            match item.kind {
                ItemKind::Test => walk(program, file, Root::Test, whole(), &mut out),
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
                }
                _ => {}
            }
        }
    }
    out
}

/// A top-level `var`'s or `let`'s initializer.
fn start<'a>(item: &Item<'a>) -> Option<Node<'a>> {
    item.binding()?.init().map(|e| e.syntax())
}

/// Records each call in `expr` that names a declared callable, at `root`.
fn walk<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    root: Root,
    expr: Node<'a>,
    out: &mut HashMap<&'a str, Vec<Root>>,
) {
    for n in preorder(expr, |_| true) {
        let Some((name, at)) = callee_of(n) else {
            continue;
        };
        // Only the program's own callables are keyed by a bare name; a
        // std module's member is keyed by its qualified name.
        if !program.symbols.callables.contains_key(name) {
            continue;
        }
        if !matches!(
            names::callee_of(program, file, at, name),
            Callee::User(Def::Fn | Def::Proc | Def::Task)
        ) {
            continue;
        }
        let roots = out.entry(name).or_default();
        if !roots.contains(&root) {
            roots.push(root);
        }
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
        // `hurt()` as a statement, and `await hurt()` in a test.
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
