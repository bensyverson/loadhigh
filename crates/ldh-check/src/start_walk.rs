//! The walk over what a top-level place's start runs (question 558 (b)):
//! its initializer outside a stored template's holes, each default it
//! reaches (start_reach.rs), and optionally each `fn` body it calls, each
//! body walked where it is first reached.

use std::collections::{HashMap, HashSet};

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::const_let::descendants;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, outside_holes};
use crate::symbols::Def;

/// Where a start's walk is: the initializer itself, a default it reaches,
/// or the body of a `fn` it calls.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Body<'a> {
    Init,
    Default(usize),
    Fn(&'a str),
}

/// One node a start runs: `root` is the range in the `var`'s declaration
/// through which it is reached (the node itself in the initializer, the
/// construction or call there that reaches it, or the `var`'s name when it
/// has no initializer), `body` where it stands and `file` its file.
pub(crate) struct Visit<'a> {
    pub root: (usize, usize),
    pub body: Body<'a>,
    pub file: usize,
    pub node: Node<'a>,
}

/// Each `fn` the program declares: its file and its body.
pub(crate) type FnBodies<'a> = HashMap<&'a str, (usize, Node<'a>)>;

/// The program's `fn`s and their bodies, the first of a name.
pub(crate) fn fn_bodies<'a>(program: &CheckedProgram<'a>) -> FnBodies<'a> {
    let mut out = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Fn) {
            let body = item.callable().and_then(|c| c.body());
            if let (Some(name), Some(body)) = (item.name(), body) {
                out.entry(name.text).or_insert((file, body.0));
            }
        }
    }
    out
}

/// Calls `visit` at each node the start of top-level `var` or `let` `item`
/// in `file` runs, in source order of the initializer, each reached body
/// walked where it is reached and once: the initializer outside its
/// holes, each default it reaches, and with `fns` the body of each `fn` it
/// calls. A `var` with no initializer runs its type's defaults.
pub(crate) fn walk_start<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    file: usize,
    item: &Item<'a>,
    fns: Option<&FnBodies<'a>>,
    mut visit: impl FnMut(Visit<'a>),
) {
    let Some(b) = item.binding() else { return };
    let mut seen: HashSet<Body<'a>> = HashSet::new();
    let Some(init) = b.init() else {
        if item.kind != ItemKind::Var {
            return;
        }
        let Some(name) = b.name() else { return };
        let Some(ty) = program.symbols.globals.get(name.text) else {
            return;
        };
        let root = (name.token.start, name.token.end());
        let reached: Vec<Body<'a>> = defaults
            .of_type(program, ty)
            .iter()
            .map(|i| Body::Default(*i))
            .collect();
        walk_reached(program, defaults, fns, root, reached, &mut seen, &mut visit);
        return;
    };
    for node in outside_holes(init.syntax()) {
        let root = node.range();
        let reached = reaches(program, defaults, fns, file, node);
        visit(Visit {
            root,
            body: Body::Init,
            file,
            node,
        });
        walk_reached(program, defaults, fns, root, reached, &mut seen, &mut visit);
    }
}

/// The bodies node `node` in `file` reaches: the defaults a call or
/// construction leaves out, and with `fns` the `fn` it calls.
fn reaches<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    fns: Option<&FnBodies<'a>>,
    file: usize,
    node: Node<'a>,
) -> Vec<Body<'a>> {
    let mut out: Vec<Body<'a>> = defaults
        .left_out(program, file, node)
        .into_iter()
        .map(Body::Default)
        .collect();
    if let Some(fns) = fns
        && node.kind() == NodeKind::CallExpr
        && let Some(callee) = node.children().next()
        && callee.kind() == NodeKind::NameRef
        && program.resolutions.get(&NodeKey::of(file, callee)) == Some(&Resolution::Item(Def::Fn))
        && let Some((&name, _)) = fns.get_key_value(callee.text().trim())
    {
        out.push(Body::Fn(name));
    }
    out
}

/// Walks each of `reached` not yet `seen`, and what they reach in turn,
/// all through `root`.
fn walk_reached<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    fns: Option<&FnBodies<'a>>,
    root: (usize, usize),
    reached: Vec<Body<'a>>,
    seen: &mut HashSet<Body<'a>>,
    visit: &mut impl FnMut(Visit<'a>),
) {
    // A worklist, reversed so the first reached is walked first.
    let mut todo: Vec<Body<'a>> = reached.into_iter().rev().collect();
    while let Some(body) = todo.pop() {
        if !seen.insert(body) {
            continue;
        }
        let (file, nodes): (usize, Vec<Node<'a>>) = match body {
            Body::Default(i) => {
                let d = &defaults.list[i];
                (d.file, outside_holes(d.expr).collect())
            }
            // A callee's holes count for every caller (rulings ▸
            // Eighty-ninth round 6, question 578).
            Body::Fn(name) => match fns.and_then(|f| f.get(name)) {
                Some(&(file, b)) => (file, descendants(b).collect()),
                None => continue,
            },
            Body::Init => continue,
        };
        let mut more = Vec::new();
        for node in nodes {
            more.extend(reaches(program, defaults, fns, file, node));
            visit(Visit {
                root,
                body,
                file,
                node,
            });
        }
        todo.extend(more.into_iter().rev());
    }
}
