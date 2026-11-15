//! D-FINALLY-EFFECT (04 §3 ▸ Lifecycle, 04 §4 ▸ `finally`; rulings ▸
//! Fifty-first round 4, question 365 (a)): a `race`'s or `par`'s `finally`
//! body is a proc body that may only write. It may not `goto`, `emit`,
//! `spawn` or `kill`, whether written in it or reached through a callable
//! it calls or through a default a construction there leaves out
//! (starts.rs), and it may not wait. A call is judged by its callee's closed
//! effect facts (closure.rs), read rather than walked again; the statement
//! the message names is found by following the first call that carries the
//! effect down to the body that writes it.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::{Context, head};
use super::calls::{Call, Callee, call_waits};
use super::facts::{Device, Target, Waits};
use super::local::Local;

/// The writes a `finally` may not make, directly or through a call.
const STOPPED: [Device; 3] = [Device::Scene, Device::Events, Device::Actors];

/// A `finally` block, and the keyword of its statement (`race` or `par`).
struct Finally<'a> {
    block: Node<'a>,
    stmt: &'static str,
}

impl Finally<'_> {
    fn holds(&self, n: Node<'_>) -> bool {
        let (s, e) = self.block.range();
        let (ns, ne) = n.range();
        s <= ns && ne <= e
    }
}

pub(crate) fn check(body: &Body<'_>, local: &Local<'_>, ctx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let finallys = finallys(body);
    if finallys.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for f in &finallys {
        direct(body, f, &mut out);
    }
    for w in &local.waits {
        // Text in a variable font is D-VARIABLE-FONT-NO-WAIT (fontwait.rs).
        if let Some(f) = holder(&finallys, w.node)
            && w.node.kind() != NodeKind::TextStmt
        {
            out.push(first(body, f, w.node, &wait_word(w.node)));
        }
    }
    // A ring's method is no callable: its name may be a proc's.
    for c in local.calls.iter().filter(|c| c.callee != Callee::Ring) {
        let Some(f) = holder(&finallys, c.node) else {
            continue;
        };
        let facts = ctx.effects_of(c);
        let reached = facts.and_then(|e| {
            e.writes.iter().find_map(|(t, _)| match t {
                Target::Device(d) if STOPPED.contains(d) => Some(t),
                _ => None,
            })
        });
        let call = head(c.node.text());
        if let Some(t) = reached {
            out.push(through_call(body, f, ctx, c, &call, t));
        } else if c.await_kw.is_some() && call_waits(c, facts.map(|e| e.waits)) != Waits::Never {
            out.push(first(body, f, c.node, &format!("await {call}")));
        }
    }
    out
}

/// The `finally` that holds `n`, if one does: the outermost ones are
/// disjoint and in source order, so a binary search finds it.
fn holder<'f, 'a>(finallys: &'f [Finally<'a>], n: Node<'_>) -> Option<&'f Finally<'a>> {
    let start = n.range().0;
    let i = finallys.partition_point(|f| f.block.range().0 <= start);
    let f = finallys.get(i.checked_sub(1)?)?;
    f.holds(n).then_some(f)
}

/// Every `finally` block of the body, outermost only: one inside another
/// is within the outer one's range.
fn finallys<'a>(body: &Body<'a>) -> Vec<Finally<'a>> {
    let mut out = Vec::new();
    let mut stack: Vec<Node<'a>> = body.stmts.iter().rev().map(|s| s.syntax()).collect();
    while let Some(n) = stack.pop() {
        let stmt = match n.kind() {
            NodeKind::RaceStmt => "race",
            NodeKind::ParStmt => "par",
            _ => "",
        };
        if !stmt.is_empty() && n.tokens().any(|t| t.text(n.source) == "finally") {
            // The `finally` is the statement's last block.
            if let Some(block) = n.children().filter(|c| c.kind() == NodeKind::Block).last() {
                out.push(Finally { block, stmt });
                stack.extend(n.children().filter(|c| c.range() != block.range()));
                continue;
            }
        }
        stack.extend(n.children());
    }
    out.sort_by_key(|f| f.block.range().0);
    out
}

/// Each `goto`, `emit`, `spawn` and `kill` written in `f`.
fn direct(body: &Body<'_>, f: &Finally<'_>, out: &mut Vec<Diagnostic>) {
    let mut stack = vec![f.block];
    while let Some(n) = stack.pop() {
        let word = match n.kind() {
            NodeKind::GotoStmt => "goto",
            NodeKind::EmitStmt => "emit",
            NodeKind::SpawnStmt | NodeKind::SpawnExpr => "spawn",
            NodeKind::KillStmt => "kill",
            _ => "",
        };
        if !word.is_empty() {
            out.push(first(body, f, n, word));
        }
        stack.extend(n.children());
    }
}

/// What a primitive wait is called: its keyword, `await` and the callee for
/// an awaited built-in.
fn wait_word(n: Node<'_>) -> String {
    let mut words = n.words().map(|w| w.text);
    match words.next() {
        Some("await") => format!("await {}", words.next().unwrap_or("")),
        Some(w) => w.to_owned(),
        None => head(n.text()),
    }
}

/// The first wording, at `n`, naming `effect`.
fn first(body: &Body<'_>, f: &Finally<'_>, n: Node<'_>, effect: &str) -> Diagnostic {
    remedy_for(
        body.at(Code::FinallyEffect, n, &[("effect", effect)]),
        f,
        effect,
    )
}

/// The second wording, at call `c` (`call`), whose facts write `t`.
fn through_call(
    body: &Body<'_>,
    f: &Finally<'_>,
    ctx: &Context<'_, '_>,
    c: &Call<'_>,
    call: &str,
    t: &Target,
) -> Diagnostic {
    let n = c.node;
    let effect = format!("call to {call}");
    match statement(ctx, c, t) {
        Some((holder, stmt)) => {
            let b = &ctx.bodies[holder];
            let line = b.line(stmt.range().0).to_string();
            let (s, e) = n.range();
            let d = Diagnostic::from_catalog_also(
                Code::FinallyEffect,
                body.parse.span(s, e),
                &[
                    ("call", call),
                    ("stmt", &head(stmt.text())),
                    ("proc", b.name),
                    ("line", &line),
                    ("effect", &effect),
                ],
            )
            .expect("08's second wording")
            .with_item(body.label.clone());
            remedy_for(d, f, &effect)
        }
        // A std member's body is not among the program's: name the effect.
        None => {
            let word = match t {
                Target::Device(Device::Scene) => "goto",
                Target::Device(Device::Events) => "emit",
                _ => "spawn or kill",
            };
            let d = body.at(Code::FinallyEffect, n, &[("effect", word)]);
            d.with_remedy(format!(
                "finally may only write; move the {effect} after the {}",
                f.stmt
            ))
        }
    }
}

/// The catalog's remedy names a race; a `par`'s `finally` names the par.
fn remedy_for(d: Diagnostic, f: &Finally<'_>, effect: &str) -> Diagnostic {
    if f.stmt == "race" {
        return d;
    }
    d.with_remedy(format!(
        "finally may only write; move the {effect} after the {}",
        f.stmt
    ))
}

/// The statement that writes `t` for call `c`, and the body that holds
/// it: the callee's own write, or else the first call in it whose callee's
/// facts write `t`, followed down, through a left-out default's body as
/// through a callable's. None for a callee whose body is not the
/// program's (a std member).
fn statement<'a>(ctx: &Context<'_, 'a>, c: &Call<'a>, t: &Target) -> Option<(usize, Node<'a>)> {
    let mut i = ctx.callee_body(c)?;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(i) {
            return None;
        }
        let l = &ctx.locals[i];
        if let Some((_, n)) = l.writes.iter().find(|(w, _)| w == t) {
            return Some((i, *n));
        }
        let next = l
            .calls
            .iter()
            .filter(|c| c.callee != Callee::Ring)
            .find(|c| ctx.effects_of(c).is_some_and(|e| e.writes_target(t)))?;
        i = ctx.callee_body(next)?;
    }
}
