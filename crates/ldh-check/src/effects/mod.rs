//! Part 2 of the checker: the effect facts (writes, reads, waits) of every
//! body, and the rules that read them (03 ▸ Callables; 04 ▸ 4. Waiting).

mod body;
mod budget;
mod callables;
mod calls;
mod cfg;
mod closure;
mod facts;
mod fontwait;
mod held;
mod hoist;
mod local;
mod moves;
mod names;
mod refwait;
mod site;
mod walk;

use std::collections::{HashMap, HashSet};

use ldh_syntax::ast::ItemKind;

use ldh_diag::Diagnostic;

pub use facts::{Device, EffectFacts, Effects, Target, Waits};

use body::BodyKind;
use local::Local;

use crate::program::CheckedProgram;

/// Computes every body's effect facts and the diagnostics of the rules
/// that read them.
pub(crate) fn analyze(program: &CheckedProgram<'_>) -> (EffectFacts, Vec<Diagnostic>) {
    let bodies = body::bodies(program.files);
    let fonts = variable_fonts(program);
    let locals: Vec<Local<'_>> = bodies
        .iter()
        .map(|b| local::local(program, b, &fonts))
        .collect();
    let index: HashMap<&str, usize> = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task))
        .map(|(i, b)| (b.name, i))
        .collect();
    let (effects, cycles) = closure::close(&bodies, &locals, &index);

    let mut diags = Vec::new();
    let ctx = callables::Context {
        bodies: &bodies,
        locals: &locals,
        effects: &effects,
        index: &index,
        calls: callables::calls_by_callee(&locals),
    };
    diags.extend(callables::check(&ctx, &cycles));
    let killable = refwait::killable(program, &bodies, &locals);
    for (b, l) in bodies.iter().zip(&locals) {
        diags.extend(cfg::check(b, l, &ctx));
        diags.extend(fontwait::check(b, l));
        if b.kind.may_wait() {
            diags.extend(refwait::check(program, b, l, &ctx, &killable));
            diags.extend(budget::check(program, b, l));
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

/// The fonts declared `variable` (02 ▸ Fonts).
fn variable_fonts<'a>(program: &CheckedProgram<'a>) -> HashSet<&'a str> {
    let mut out = HashSet::new();
    for f in program.files {
        out.extend(
            f.file()
                .items()
                .filter(|i| {
                    i.kind == ItemKind::Font && i.item_words().iter().any(|w| w.text == "variable")
                })
                .filter_map(|i| i.name().map(|n| n.text)),
        );
    }
    out
}
