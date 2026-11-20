//! D-RECURSION through a default (review rv111 F3): the call graph is
//! acyclic (03 ▸ Callables), and a construction's left-out fields'
//! defaults, and a call's left-out parameters' defaults, are evaluated
//! with it (start_reach.rs), so they are calls. A `fn`, `proc` or `task`
//! that reaches itself through one recurses as surely as one that calls
//! itself, and so does a default whose evaluation constructs what leaves
//! it out again: `record R { x: u8 = f() }` with `fn f` building `R()`
//! never ends.
//!
//! The graph's nodes are the program's callables (each body, a template's
//! holes included, as the effect facts read it) and its defaults (outside
//! a stored template's holes, which are read where the template is shown);
//! an edge is a call by name or a default a call or construction leaves
//! out, a payload variant written bare included. Each strongly connected
//! component with a cycle and a default in it is one cause, reported once:
//! at the first callable on it in source order that leaves a default of
//! it out, in the first wording naming that default, or with no callable
//! on it at its first default, in the third. A cycle of callables alone is
//! the effect pass's (effects/callables.rs), so a component holding one is
//! left to it; a `let` on a cycle is the second wording's
//! (const_cycles.rs), which follows defaults too; a default of a record or
//! union that holds itself is D-TYPE-HOLDS-ITSELF's alone, since nothing
//! can construct one. Linear: one read of each body, one Tarjan.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use crate::components::components;
use crate::const_let::descendants;
use crate::holds_itself::holders;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, Of, outside_holes};
use crate::symbols::Def;

const REMEDY: &str = "pass the value where the default is left out, or give the default a value that reaches none of them";

/// A callable of the program, the first of a name.
struct Callable<'a> {
    word: &'static str,
    name: &'a str,
    file: usize,
    /// Its name's range.
    at: (usize, usize),
    body: Node<'a>,
}

/// An edge of the graph: the node it leads to, and the call or
/// construction that leads there.
type Edge<'a> = (usize, Node<'a>);

/// Every D-RECURSION through a default in `program`.
pub(crate) fn check<'a>(program: &CheckedProgram<'a>, defaults: &Defaults<'a>) -> Vec<Diagnostic> {
    if defaults.list.is_empty() {
        return Vec::new();
    }
    let callables = callables(program);
    let n = defaults.list.len();
    let index: HashMap<&str, usize> = callables
        .iter()
        .enumerate()
        .map(|(k, c)| (c.name, n + k))
        .collect();
    let reaches = |file: usize, node: Node<'a>| -> Vec<usize> {
        let mut out = defaults.left_out(program, file, node);
        // A call statement and an `await` form leave defaults out too
        // (`show(1)`, `await t()`), and call by a bare name in a place.
        out.extend(defaults.stated(program, file, node));
        let callee = match node.kind() {
            NodeKind::CallExpr => node
                .children()
                .next()
                .filter(|c| c.kind() == NodeKind::NameRef),
            NodeKind::CallStmt | NodeKind::WaitExpr => node.child(NodeKind::Place),
            _ => None,
        };
        if let Some(callee) = callee
            && matches!(
                program.resolutions.get(&NodeKey::of(file, callee)),
                Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task))
            )
            && let Some(&j) = index.get(callee.text().trim())
        {
            out.push(j);
        }
        out
    };
    let edges_of = |file: usize, nodes: &mut dyn Iterator<Item = Node<'a>>| {
        let mut out: Vec<Edge<'a>> = Vec::new();
        let mut seen = HashSet::new();
        for node in nodes {
            for j in reaches(file, node) {
                if seen.insert(j) {
                    out.push((j, node));
                }
            }
        }
        out
    };
    let mut edges: Vec<Vec<Edge<'a>>> = Vec::with_capacity(n + callables.len());
    for d in &defaults.list {
        edges.push(edges_of(d.file, &mut outside_holes(d.expr)));
    }
    for c in &callables {
        edges.push(edges_of(c.file, &mut descendants(c.body)));
    }
    let plain: Vec<Vec<usize>> = edges
        .iter()
        .map(|e| e.iter().map(|(j, _)| *j).collect())
        .collect();
    // The callables on a cycle of calls alone, the effect pass's.
    let calls_only: Vec<Vec<usize>> = plain
        .iter()
        .enumerate()
        .map(|(i, e)| {
            if i < n {
                Vec::new()
            } else {
                e.iter().copied().filter(|&j| j >= n).collect()
            }
        })
        .collect();
    let mut recursive = vec![false; plain.len()];
    for comp in components(&calls_only) {
        if comp.len() > 1 || calls_only[comp[0]].contains(&comp[0]) {
            comp.iter().for_each(|&i| recursive[i] = true);
        }
    }
    let holders = holders(program);
    let mut out = Vec::new();
    for comp in components(&plain) {
        let cyclic = comp.len() > 1 || plain[comp[0]].contains(&comp[0]);
        if !cyclic || comp[0] >= n || comp.iter().any(|&i| recursive[i]) {
            continue;
        }
        let held = comp
            .iter()
            .filter(|&&i| i < n)
            .any(|&i| match defaults.list[i].of {
                Of::Record { record: owner, .. } | Of::Payload { union: owner, .. } => {
                    holders.contains(owner)
                }
                Of::Param { .. } => false,
            });
        if held {
            continue;
        }
        let inside: HashSet<usize> = comp.iter().copied().collect();
        out.extend(report(
            program, defaults, &callables, &edges, &comp, &inside,
        ));
    }
    out
}

/// The diagnostic of cyclic component `comp` (ascending, its defaults
/// first): at its first callable with an edge to one of its defaults, or
/// with none at its first default with an edge inside it.
fn report<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    callables: &[Callable<'a>],
    edges: &[Vec<Edge<'a>>],
    comp: &[usize],
    inside: &HashSet<usize>,
) -> Option<Diagnostic> {
    let n = defaults.list.len();
    let first_in = |i: usize, want_default: bool| {
        edges[i]
            .iter()
            .find(|(j, _)| inside.contains(j) && (!want_default || *j < n))
    };
    for &i in comp.iter().filter(|&&i| i >= n) {
        let Some(&(j, _)) = first_in(i, true) else {
            continue;
        };
        let c = &callables[i - n];
        let via = defaults.list[j].describe();
        let d = Diagnostic::from_catalog(
            Code::Recursion,
            program.files[c.file].span(c.at.0, c.at.1),
            &[("kind", c.word), ("name", c.name), ("via", &via)],
        )
        .expect("08's template for D-RECURSION")
        .with_remedy(REMEDY)
        .with_item(format!("{} {}", c.word, c.name));
        return Some(d);
    }
    let i = comp[0];
    let &(_, via) = first_in(i, false)?;
    let d = &defaults.list[i];
    let (start, end) = d.expr.range();
    let item = match d.of {
        Of::Record { record, .. } => format!("record {record}"),
        Of::Payload { union, .. } => format!("union {union}"),
        Of::Param { word, callable, .. } => format!("{word} {callable}"),
    };
    Some(
        Diagnostic::from_catalog_alternative(
            Code::Recursion,
            1,
            program.files[d.file].span(start, end),
            &[("default", &d.describe()), ("via", via.text().trim())],
        )
        .expect("08's third wording for D-RECURSION")
        .with_remedy(REMEDY)
        .with_item(item),
    )
}

/// The program's `fn`s, `proc`s and `task`s with a body, the first of a
/// name, in source order.
fn callables<'a>(program: &CheckedProgram<'a>) -> Vec<Callable<'a>> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let word = match item.kind {
                ItemKind::Fn => "fn",
                ItemKind::Proc => "proc",
                ItemKind::Task => "task",
                _ => continue,
            };
            let Some(name) = item.name() else { continue };
            let Some(body) = item.callable().and_then(|c| c.body()) else {
                continue;
            };
            if seen.insert(name.text) {
                out.push(Callable {
                    word,
                    name: name.text,
                    file,
                    at: (name.token.start, name.token.end()),
                    body: body.0,
                });
            }
        }
    }
    out
}
