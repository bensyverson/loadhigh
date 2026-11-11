//! Exclusivity against the callee's writes: a by-value argument to a `fn`
//! or `proc` is not copied (rulings ▸ Twenty-eighth round 8, open question
//! 38), and an `inout` argument is written through its parameter (03 ▸
//! Parameters ▸ Exclusivity), so a call may pass neither as a place its
//! callee writes otherwise, its callees' writes included. A callee's
//! writes through its own `inout` parameters are `Param` in its facts and
//! overlap nothing here. A task copies its by-value arguments at the call
//! (rulings ▸ Thirty-third round 3, open question 66), and takes no
//! `inout` (D-INOUT-IN-TASK), so a task's call is never refused here. An
//! `inout` argument overlapping a place the callee only reads, and an
//! actor argument against the callee's facts, are not checked (open
//! question 272; the facts name an actor's field by kind, so a write
//! through the callee's own parameter would overlap its argument).
//! D-EXCLUSIVITY in its second wording, at the call. A call exclusivity.rs
//! already refused for overlapping arguments is left to it
//! ([`CheckedProgram::exclusive_calls`]): one call, one D-EXCLUSIVITY.
//!
//! The facts name a place by its variable or field (facts.rs ▸ Target), so
//! passing `stats.hp` to a callee that writes `stats.mp` is refused, and a
//! field of any actor of a kind overlaps that field of every actor of it:
//! conservative, as a dynamic index is (03 ▸ Parameters).

use ldh_diag::{Code, Diagnostic};

use super::body::Body;
use super::callables::Context;
use super::facts::Target;
use super::local::Local;
use crate::program::{CheckedProgram, NodeKey};
use crate::symbols::Def;

/// The calls in body `b` (whose own facts are `l`) that pass a place the
/// callee writes by value.
pub(crate) fn check(
    program: &CheckedProgram<'_>,
    b: &Body<'_>,
    l: &Local<'_>,
    ctx: &Context<'_, '_>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut reported = Vec::new();
    for p in &l.passed {
        if reported.contains(&p.call) {
            continue;
        }
        let call = &l.calls[p.call];
        let task = program.symbols.callable(call.name).map(|s| s.def) == Some(Def::Task);
        if task {
            continue;
        }
        if program
            .exclusive_calls
            .contains(&NodeKey::of(b.file, call.node))
        {
            continue;
        }
        let Some(effects) = ctx.callable(call.name) else {
            continue;
        };
        let Some((written, _)) = effects
            .writes
            .iter()
            .find(|(w, _)| overlaps(program, w, &p.target))
        else {
            continue;
        };
        reported.push(p.call);
        let (start, end) = call.node.range();
        let written = written.to_string();
        let d = Diagnostic::from_catalog_also(
            Code::Exclusivity,
            b.parse.span(start, end),
            &[
                ("call", call.node.text()),
                ("written", &written),
                ("callee", call.name),
                ("beside", p.arg.text()),
            ],
        )
        .expect("08's second wording for D-EXCLUSIVITY")
        .with_item(b.label.clone());
        out.push(d);
    }
    out
}

/// Whether a write to `w` can change what `t` names: the same place, or a
/// protocol's field and that field of a kind conforming to it.
fn overlaps(program: &CheckedProgram<'_>, w: &Target, t: &Target) -> bool {
    let conforms = |kind: &str, protocol: &str| {
        protocol == "Actor"
            || program
                .symbols
                .kinds
                .get(kind)
                .is_some_and(|k| k.conforms.contains(&protocol))
    };
    match (w, t) {
        _ if w == t => true,
        (Target::ProtocolField { protocol, field }, Target::Field { owner, field: f })
        | (Target::Field { owner, field: f }, Target::ProtocolField { protocol, field }) => {
            field == f && conforms(owner, protocol)
        }
        (Target::ProtocolField { field, .. }, Target::ProtocolField { field: f, .. }) => field == f,
        _ => false,
    }
}
