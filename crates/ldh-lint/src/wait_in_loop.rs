//! L-WAIT-IN-LOOP-NO-GUARD (08 ▸ Lint catalog; 04 §5 ▸ Suspension): a
//! named `suspend` freezes only the pools and kinds it names, so an actor
//! it leaves out keeps counting its `wait N` through the suspension,
//! which the author may have meant to pause too.
//!
//! Reach: each `suspend` naming a set (not `suspend others`) in a task in
//! the program's own files; each scene that can run that task (its own
//! code, or the code of a kind it can hold, calls it, through any chain of
//! calls); and each kind that scene can hold (ldh-ir's spawn index) that
//! the set names neither as a kind nor through a pool of it (a kind the
//! scene also holds outside the named pools is not frozen), and whose own
//! bodies do not reach the task (the issuer's loop is inside the task
//! while it suspends), at the first
//! `wait N` that stands inside a loop (`loop`, `while`, `repeat`, `for`)
//! in the kind's script or handlers. Each kind is reported once, naming
//! the first such suspend in source order. A `suspend` in a scene's own
//! script or a proc is not 08's row (`task {task}`); a scene that waits in
//! a loop is not judged, and nor is a wait in a callable the kind calls.
//! Each body's calls are summarized once; each scene's reach is a closure
//! over those summaries, as the spawn index's is.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Call, CallableId, CallableKind, Callee, Frozen, KindId, PoolId, Stmt, StmtKind, Suspended,
    WaitFor,
};
use ldh_ir::spawns::{Filled, Spawns};

use crate::Ctx;
use crate::units::Owner;
use crate::walk::{self, Visit};

/// A body's direct callees, and its suspends.
#[derive(Default)]
struct Calls<'a> {
    callees: Vec<CallableId>,
    suspends: Vec<(&'a Stmt, &'a [Frozen])>,
}

impl<'a> Visit<'a> for Calls<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Suspend {
                which: Suspended::Named(set),
                ..
            } => self.suspends.push((s, set)),
            StmtKind::Call(c) => self.call(c),
            StmtKind::Await(ldh_ir::ast::Wait::Task(c)) => self.call(c),
            _ => {}
        }
    }

    fn expr(&mut self, e: &'a ldh_ir::ast::Expr) {
        match &e.kind {
            ldh_ir::ast::ExprKind::Call(c) => self.call(c),
            ldh_ir::ast::ExprKind::Await(w) => {
                if let ldh_ir::ast::Wait::Task(c) = w.as_ref() {
                    self.call(c);
                }
            }
            _ => {}
        }
    }
}

impl Calls<'_> {
    fn call(&mut self, c: &Call) {
        if let Callee::Fn(t) | Callee::Proc(t) | Callee::Task(t) = c.callee {
            self.callees.push(t);
        }
    }
}

/// The first `wait N` inside a loop, at any depth.
#[derive(Default)]
struct LoopWait<'a> {
    loops: usize,
    found: Option<&'a Stmt>,
}

impl<'a> Visit<'a> for LoopWait<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        match s.kind {
            StmtKind::While { .. } | StmtKind::Repeat { .. } | StmtKind::For { .. } => {
                self.loops += 1
            }
            StmtKind::Wait(WaitFor::Frames(_)) if self.loops > 0 && self.found.is_none() => {
                self.found = Some(s)
            }
            _ => {}
        }
    }

    fn leave(&mut self, s: &'a Stmt) {
        if matches!(
            s.kind,
            StmtKind::While { .. } | StmtKind::Repeat { .. } | StmtKind::For { .. }
        ) {
            self.loops -= 1;
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let t = cx.typed;
    let units = walk::units(cx);
    // Each body's callees, by owner; the suspends in tasks.
    let mut kind_calls: Vec<Vec<CallableId>> = vec![Vec::new(); t.kinds.len()];
    let mut scene_calls: Vec<Vec<CallableId>> = vec![Vec::new(); t.scenes.len()];
    let mut callable_calls: Vec<Vec<CallableId>> = vec![Vec::new(); t.callables.len()];
    let mut kind_units: Vec<Vec<usize>> = vec![Vec::new(); t.kinds.len()];
    let mut suspends = Vec::new();
    for (i, u) in units.iter().enumerate() {
        let mut c = Calls::default();
        walk::unit(u, &mut c);
        match u.owner {
            Owner::Kind(k) => {
                kind_calls[k.0 as usize].extend(c.callees);
                kind_units[k.0 as usize].push(i);
            }
            Owner::Scene(s) => scene_calls[s.0 as usize].extend(c.callees),
            Owner::Callable(f) => {
                callable_calls[f.0 as usize].extend(c.callees);
                if t.callables[f.0 as usize].kind == CallableKind::Task {
                    suspends.extend(c.suspends.into_iter().map(|(s, set)| (f, s, set)));
                }
            }
            Owner::Test => {}
        }
    }
    if suspends.is_empty() {
        return Vec::new();
    }
    // Callables std's bodies call are not in `units`; walk them once too.
    for (i, c) in t.callables.iter().enumerate() {
        if !cx.in_program(c.origin) {
            let mut calls = Calls::default();
            walk::block(&c.body.block, &mut calls);
            callable_calls[i] = calls.callees;
        }
    }
    suspends.sort_by_key(|(_, s, _)| (s.origin.file.0, s.origin.span.start));
    let spawns = Spawns::new(t);
    let mut reported: HashSet<KindId> = HashSet::new();
    let mut issues: HashMap<(KindId, CallableId), bool> = HashMap::new();
    let mut out = Vec::new();
    let mut waits: Vec<Option<Option<&Stmt>>> = vec![None; t.kinds.len()];
    for (si, scene) in t.scenes.iter().enumerate() {
        if !cx.in_program(scene.origin) {
            continue;
        }
        let places = spawns.scene(ldh_ir::ast::SceneId(si as u32));
        let mut held: Vec<KindId> = places.iter().map(|s| s.kind).collect();
        held.dedup();
        // The callables this scene can run.
        let mut seen = vec![false; t.callables.len()];
        let mut stack: Vec<CallableId> = scene_calls[si].clone();
        for k in &held {
            stack.extend(kind_calls[k.0 as usize].iter().copied());
        }
        while let Some(f) = stack.pop() {
            if std::mem::replace(&mut seen[f.0 as usize], true) {
                continue;
            }
            stack.extend(callable_calls[f.0 as usize].iter().copied());
        }
        for &(task, s, set) in &suspends {
            if !seen[task.0 as usize] {
                continue;
            }
            for &k in &held {
                // Frozen when the set names the kind, or every place the
                // scene holds it (a pool parameter's, unknown, counts as
                // frozen) is a pool the set names.
                let names_pool =
                    |p: PoolId| set.iter().any(|f| matches!(*f, Frozen::Pool(q) if q == p));
                let frozen = set.iter().any(|f| matches!(*f, Frozen::Kind(j) if j == k))
                    || places
                        .iter()
                        .filter(|p| p.kind == k)
                        .all(|p| match p.filled {
                            Filled::Single => false,
                            Filled::Pool(q) | Filled::Passed(q) => names_pool(q),
                            Filled::Param => true,
                        });
                if frozen || reported.contains(&k) || !cx.in_program(t.kinds[k.0 as usize].origin) {
                    continue;
                }
                // The kind's own code runs the task (the issuer): its loop
                // is inside the task while it suspends.
                if *issues
                    .entry((k, task))
                    .or_insert_with(|| reaches(&kind_calls[k.0 as usize], &callable_calls, task))
                {
                    continue;
                }
                let found = *waits[k.0 as usize].get_or_insert_with(|| {
                    let mut lw = LoopWait::default();
                    for &i in &kind_units[k.0 as usize] {
                        walk::unit(&units[i], &mut lw);
                    }
                    lw.found
                });
                let Some(w) = found else { continue };
                if !cx.own(w.origin) {
                    continue;
                }
                reported.insert(k);
                out.push(report(cx, k, w, task, s));
            }
        }
    }
    out
}

/// Whether a body calling `direct` reaches `target` through any chain.
fn reaches(direct: &[CallableId], calls: &[Vec<CallableId>], target: CallableId) -> bool {
    let mut seen = vec![false; calls.len()];
    let mut stack = direct.to_vec();
    while let Some(f) = stack.pop() {
        if f == target {
            return true;
        }
        if std::mem::replace(&mut seen[f.0 as usize], true) {
            continue;
        }
        stack.extend(calls[f.0 as usize].iter().copied());
    }
    false
}

fn report(cx: &Ctx<'_>, k: KindId, w: &Stmt, task: CallableId, s: &Stmt) -> Diagnostic {
    let kind = &cx.typed.kinds[k.0 as usize].name;
    let owner = format!("actor {kind}");
    // The set as written, between `suspend` and its block.
    let text = cx.text(s.origin);
    let set = text
        .trim_start()
        .trim_start_matches("suspend")
        .split('{')
        .next()
        .unwrap_or("")
        .trim();
    let line = cx.line(w.origin).to_string();
    let d = cx
        .diag(
            Code::WaitInLoopNoGuard,
            w.origin,
            &[
                ("wait", cx.text(w.origin).trim()),
                ("owner", &owner),
                ("line", &line),
                ("task", &cx.typed.callables[task.0 as usize].name),
                ("set", set),
                ("name", kind),
            ],
        )
        .with_item(owner.clone());
    // The suggestion names the kind in the set, right after its last
    // member: suspending it too pauses its wait (diagnostics audit ▸
    // Part 1).
    let Some(brace) = text.find('{') else {
        return d;
    };
    let at = s.origin.span.start as usize + text[..brace].trim_end().len();
    let span = cx.parse(s.origin).span(at, at);
    d.clone()
        .with_suggestion(span, "", format!(", {kind}"))
        .unwrap_or(d)
}
