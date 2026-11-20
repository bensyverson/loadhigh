//! The expressions D-DEFAULT-NEEDS-TRAIL roots besides the owners' field
//! defaults (default_trail.rs): those the runtime evaluates outside every
//! trail. In a body, a spawn's arguments (run inside the spawn, after the
//! new actor's defaults), a handler's condition (a `when` trigger's, and
//! the guard after another trigger's `when`, tested by the scheduler
//! before the handler's trail runs) and a `wait until` condition (tested
//! by the scheduler each tick before the waiting trail resumes; its first
//! test is the statement's, on the trail, but every later one is not):
//! ldh-interp lifecycle.rs ▸ spawn_in, scheduler.rs ▸ edge, guard_holds
//! and due, race.rs ▸ branch_due (review rv189 F4). Outside every body, a
//! scene's `map LEVELS[i]` index and a map legend spawn's argument, both
//! evaluated at the scene's start (lifecycle.rs, legend.rs), each walked
//! alone as a scene's field default is.
//!
//! In a body only the defaults its constructions and calls leave out
//! count: a proc called there is D-PROC-IN-EXPRESSION, and a `fn` reaches
//! no such statement (D-FN-IMPURE). Walked alone, every call counts, since
//! no rule refuses a proc called in a map index or a legend argument.
//!
//! Not roots: `wait N`'s count and every other statement's expression are
//! evaluated by the statement, on its trail (question 352); a raster
//! band's value is `fn`-pure (decl_calls.rs); a top-level `var`'s start
//! reaches no proc at all (decl_calls.rs); a top-level `let` is a
//! constant; a test's statements are not scene code.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, ItemKind, Node};

use super::body::{Body, BodyKind};
use super::callables::Context;
use super::calls::{Call, Callee};
use super::default_trail::entries;
use super::env::Env;
use super::local::{Local, local};
use super::starts::{alone, scene_default};
use super::walk::preorder;
use crate::program::CheckedProgram;

/// A handler's condition, as a report names it.
pub(super) const CONDITION: &str = "a handler's condition";
/// A `wait until` condition, as a report names it.
pub(super) const UNTIL: &str = "a wait until condition";
const MAP_INDEX: &str = "a scene's map index";
const LEGEND: &str = "a legend spawn's argument";

/// What an off-trail expression in a body is.
pub(super) enum What<'a> {
    /// A spawn's arguments.
    Spawn(Node<'a>),
    /// Any other, as a report names it.
    Place(&'static str),
}

/// An expression in a body that runs outside every trail and leaves out
/// a default by a construction or call in it.
pub(super) struct Site<'a> {
    /// The body it is written in, by its index among the pass's bodies.
    pub body: usize,
    pub what: What<'a>,
    /// Each default a construction or call in it leaves out, in the body's
    /// call order: the construction or call, and the default's body.
    pub calls: Vec<(Node<'a>, usize)>,
}

/// An expression no body holds, evaluated at a scene's start, walked
/// alone.
pub(super) struct Detached<'a> {
    pub place: &'static str,
    pub body: Body<'a>,
    pub local: Local<'a>,
}

fn leaves_out(c: &Call<'_>) -> bool {
    matches!(c.callee, Callee::Default(_))
}

/// Each off-trail expression in a body whose constructions or calls
/// leave out a default, in body and source order.
pub(super) fn sites<'a>(ctx: &Context<'_, 'a>) -> Vec<Site<'a>> {
    let mut out = Vec::new();
    for (b, body) in ctx.bodies.iter().enumerate() {
        if !ctx.locals[b].calls.iter().any(leaves_out) {
            continue;
        }
        let mut ranges = ranges(body);
        if ranges.is_empty() {
            continue;
        }
        // A spawn, a condition and a `wait until` stand in none of the
        // others (a spawn is a statement or a `let`'s value), so the
        // ranges do not nest.
        ranges.sort_by_key(|&((from, _), _)| from);
        let mut calls: Vec<Vec<(Node<'a>, usize)>> = vec![Vec::new(); ranges.len()];
        for (c, j) in entries(ctx, &ctx.locals[b]).filter(|(c, _)| leaves_out(c)) {
            let (s, e) = c.node.range();
            let i = ranges.partition_point(|&((from, _), _)| from <= s);
            if let Some(i) = i.checked_sub(1)
                && e <= ranges[i].0.1
            {
                calls[i].push((c.node, j));
            }
        }
        for ((_, what), calls) in ranges.into_iter().zip(calls) {
            if !calls.is_empty() {
                out.push(Site {
                    body: b,
                    what,
                    calls,
                });
            }
        }
    }
    out
}

/// Each off-trail expression of body `body`, by its range.
fn ranges<'a>(body: &Body<'a>) -> Vec<((usize, usize), What<'a>)> {
    let mut out: Vec<((usize, usize), What<'a>)> = body
        .stmts
        .iter()
        .map(|s| s.syntax())
        .chain(body.conds.iter().copied())
        .flat_map(|r| preorder(r, |_| true))
        .filter_map(|n| match n.kind() {
            NodeKind::SpawnStmt | NodeKind::SpawnExpr => {
                Some((n.child(NodeKind::Args)?.range(), What::Spawn(n)))
            }
            NodeKind::WaitStmt if n.has_word("until") => Some((
                n.children().find(|c| Expr::cast(*c).is_some())?.range(),
                What::Place(UNTIL),
            )),
            _ => None,
        })
        .collect();
    // A default's body holds its expression in `conds` too: only a
    // handler's are conditions.
    if body.kind == BodyKind::Handler {
        out.extend(
            body.conds
                .iter()
                .map(|c| (c.range(), What::Place(CONDITION))),
        );
    }
    out
}

/// Each scene's `map` index and each legend spawn's argument, in file and
/// source order, walked alone.
pub(super) fn detached<'a>(env: &Env<'a>, program: &CheckedProgram<'a>) -> Vec<Detached<'a>> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let Some(name) = item.name().map(|n| n.text) else {
                continue;
            };
            let node = Node::new(item.syntax(), item.source_text());
            let exprs: Vec<(Node<'a>, &'static str)> = match item.kind {
                // A setting stands in the scene's body, beside its fields,
                // handlers and script, whose statements hold none.
                ItemKind::Scene => preorder(node, |n| {
                    !matches!(
                        n.kind(),
                        NodeKind::Handler | NodeKind::Field | NodeKind::Block
                    ) && Expr::cast(n).is_none()
                })
                .into_iter()
                .filter(|c| c.kind() == NodeKind::MapDecl)
                .flat_map(|d| d.children().filter(|c| Expr::cast(*c).is_some()))
                .map(|e| (e, MAP_INDEX))
                .collect(),
                ItemKind::Map => preorder(node, |_| true)
                    .into_iter()
                    .filter(|d| d.kind() == NodeKind::LegendEntry)
                    .filter_map(|d| d.child(NodeKind::Args))
                    .flat_map(|a| a.children().filter_map(Arg::cast))
                    .filter_map(|a| a.value().map(|v| (v.syntax(), LEGEND)))
                    .collect(),
                _ => continue,
            };
            let label = format!(
                "{} {name}",
                if item.kind == ItemKind::Scene {
                    "scene"
                } else {
                    "map"
                }
            );
            for (e, place) in exprs {
                let body = match item.kind {
                    ItemKind::Scene => scene_default(parse, file, e, name, label.clone()),
                    _ => alone(parse, file, e, name, label.clone()),
                };
                let local = local(program, &body, env);
                out.push(Detached { place, body, local });
            }
        }
    }
    out
}
