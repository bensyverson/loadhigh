//! Part 2 of the checker: the effect facts (writes, reads, waits) of every
//! body, and the rules that read them (03 ▸ Callables; 04 ▸ 4. Waiting).

mod body;
mod budget;
mod callables;
mod cfg;
mod facts;
mod local;
mod refwait;

use std::collections::HashMap;

use ldh_diag::Diagnostic;

pub use facts::{Device, EffectFacts, Effects, Target, Waits};

use body::{Body, BodyKind};
use local::{Callee, Local};

use crate::program::{CheckedProgram, NodeKey};

/// Computes every body's effect facts and the diagnostics of the rules
/// that read them.
pub(crate) fn analyze(program: &CheckedProgram<'_>) -> (EffectFacts, Vec<Diagnostic>) {
    let bodies = body::bodies(program.files);
    let locals: Vec<Local<'_>> = bodies.iter().map(|b| local::local(program, b)).collect();
    let index: HashMap<&str, usize> = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task))
        .map(|(i, b)| (b.name, i))
        .collect();
    let mut closure = Closure {
        bodies: &bodies,
        locals: &locals,
        index: &index,
        done: vec![None; bodies.len()],
        active: Vec::new(),
        cycles: Vec::new(),
    };
    let effects: Vec<Effects> = (0..bodies.len()).map(|i| closure.effects(i)).collect();
    let cycles = std::mem::take(&mut closure.cycles);

    let mut diags = Vec::new();
    let ctx = callables::Context {
        bodies: &bodies,
        locals: &locals,
        effects: &effects,
        index: &index,
    };
    diags.extend(callables::check(&ctx, &cycles));
    let killable = refwait::killable(program, &bodies, &locals);
    for b in &bodies {
        diags.extend(cfg::check(b, &ctx));
        if b.kind.may_wait() {
            diags.extend(refwait::check(program, b, &ctx, &killable));
            diags.extend(budget::check(program, b));
        }
    }

    let mut facts = EffectFacts::default();
    for (b, e) in bodies.iter().zip(effects) {
        facts.bodies.insert(b.key, e);
        match b.kind {
            BodyKind::Fn | BodyKind::Proc | BodyKind::Task => {
                facts.callables.insert(b.name.to_owned(), b.key);
            }
            BodyKind::Script => {
                facts.owners.insert(b.name.to_owned(), b.key);
            }
            BodyKind::Handler => facts
                .handlers
                .entry(b.name.to_owned())
                .or_default()
                .push(b.key),
        }
    }
    (facts, diags)
}

/// The transitive closure of the effect facts over the call graph.
struct Closure<'c, 'a> {
    bodies: &'c [Body<'a>],
    locals: &'c [Local<'a>],
    index: &'c HashMap<&'a str, usize>,
    done: Vec<Option<Effects>>,
    /// The callables whose facts are being computed, outermost first.
    active: Vec<usize>,
    /// Each call that closes a cycle: the caller and the callee.
    cycles: Vec<(usize, usize)>,
}

impl Closure<'_, '_> {
    fn effects(&mut self, i: usize) -> Effects {
        if let Some(e) = &self.done[i] {
            return e.clone();
        }
        self.active.push(i);
        let body = &self.bodies[i];
        let local = &self.locals[i];
        let key = |n| NodeKey::of(body.file, n);
        let mut e = Effects {
            writes: local
                .writes
                .iter()
                .map(|(t, n)| (t.clone(), key(*n)))
                .collect(),
            reads: local.reads.clone(),
            waits: local
                .waits
                .iter()
                .map(|w| w.waits)
                .max()
                .unwrap_or_default(),
            complete: local.complete,
        };
        for call in &local.calls {
            let Callee::User(def) = call.callee else {
                continue;
            };
            let Some(&j) = self.index.get(call.name) else {
                continue;
            };
            if self.active.contains(&j) {
                self.cycles.push((i, j));
                e.complete = false;
                continue;
            }
            let callee = self.effects(j);
            for (t, _) in &callee.writes {
                if !matches!(t, Target::Param(_)) && !e.writes_target(t) {
                    e.writes.push((t.clone(), key(call.node)));
                }
            }
            for t in &callee.reads {
                if !matches!(t, Target::Param(_)) && !e.reads.contains(t) {
                    e.reads.push(t.clone());
                }
            }
            // A task called without await discards its waits
            // (D-TASK-WITHOUT-AWAIT).
            if call.await_kw.is_some() || def != crate::symbols::Def::Task {
                e.waits = e.waits.max(callee.waits);
            }
            e.complete &= callee.complete;
        }
        if body.timed_trigger {
            e.waits = Waits::Timed;
        }
        self.active.pop();
        self.done[i] = Some(e.clone());
        e
    }
}
