//! Exclusivity against the callee's writes: a by-value argument to a `fn`
//! or `proc` is not copied (rulings ▸ Twenty-eighth round 8, open question
//! 38), and an `inout` argument is written through its parameter (03 ▸
//! Parameters ▸ Exclusivity), so a call may pass neither as a place its
//! callee writes otherwise, its callees' writes included. A callee's
//! writes through its own `inout` parameters are `Param` in its facts and
//! overlap nothing here. A task copies its by-value arguments at the call
//! (rulings ▸ Thirty-third round 3, open question 66), and takes no
//! `inout` (D-INOUT-IN-TASK), so a task's call is never refused here.
//! D-EXCLUSIVITY in its second wording, at the call. An `inout` argument
//! overlapping a place the callee reads, its callees' reads included, and
//! does not write is refused in the third wording (question 272 (1)) when
//! the callee, or a callee of its, writes through that parameter (question
//! 524 (b); facts.rs ▸ Effects::param_writes): the callee would read its
//! own writes through it. An actor or pool argument is checked against
//! the callee's second fact set, the accesses not made through an actor
//! or pool parameter (question 272 (2); facts.rs ▸ Effects::foreign), by
//! what its parameter's type reaches ([`actor_overlap`]): the facts name
//! an actor's field by kind, so against every access a write through the
//! callee's own parameter would overlap its argument. A call exclusivity.rs
//! already refused for overlapping arguments is left to it
//! ([`CheckedProgram::exclusive_calls`]): one call, one D-EXCLUSIVITY.
//!
//! The facts name a place by its variable or field (facts.rs ▸ Target), so
//! passing `stats.hp` to a callee that writes `stats.mp` is refused, and a
//! field of any actor of a kind overlaps that field of every actor of it:
//! conservative, as a dynamic index is (03 ▸ Parameters).

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};

use super::body::Body;
use super::callables::Context;
use super::calls::Call;
use super::closed::Memo;
use super::facts::{SourceRange, Target};
use super::local::ActorArg;
use super::local::Local;
use super::paths::actor_field;
use crate::program::{CheckedProgram, NodeKey};
use crate::symbols::Def;
use crate::ty::Ty;

/// What each callee's second fact set holds of the fields an actor
/// argument's parameter reaches, by the actor's type and the parameter's
/// protocol, shared by every body's calls (closed.rs ▸ any_field_write),
/// so a chain passing one actor down is judged in time linear in it
/// (review rv161 F7).
#[derive(Default)]
pub(crate) struct ActorMemo {
    by_reach: HashMap<(Ty, Option<String>), (Memo, Memo)>,
}

/// The calls in body `b` (whose own facts are `l`) that pass a place the
/// callee writes by value.
pub(crate) fn check(
    program: &CheckedProgram<'_>,
    b: &Body<'_>,
    l: &Local<'_>,
    ctx: &Context<'_, '_>,
    memo: &mut ActorMemo,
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
        let (start, end) = call.node.range();
        let span = b.parse.span(start, end);
        let d = if let Some(written) = callee_write(program, ctx, call.name, &p.target) {
            Diagnostic::from_catalog_also(
                Code::Exclusivity,
                span,
                &[
                    ("call", call.node.text()),
                    ("written", &written.to_string()),
                    ("callee", call.name),
                    ("beside", p.arg.text()),
                ],
            )
            .expect("08's second wording for D-EXCLUSIVITY")
        } else if p.lent
            && let Some(read) = lent_read(program, ctx, call.name, p.param, &p.target)
        {
            Diagnostic::from_catalog_alternative(
                Code::Exclusivity,
                1,
                span,
                &[
                    ("call", call.node.text()),
                    ("passed", p.arg.text()),
                    ("callee", call.name),
                    ("read", &read.to_string()),
                ],
            )
            .expect("08's third wording for D-EXCLUSIVITY")
        } else {
            continue;
        };
        reported.push(p.call);
        out.push(d.with_item(b.label.clone()));
    }
    for a in &l.actor_args {
        if reported.contains(&a.call) {
            continue;
        }
        let call = &l.calls[a.call];
        if program
            .exclusive_calls
            .contains(&NodeKey::of(b.file, call.node))
        {
            continue;
        }
        let Some(d) = actor_overlap(program, ctx, b, call, a, memo) else {
            continue;
        };
        reported.push(a.call);
        out.push(d.with_item(b.label.clone()));
    }
    out
}

/// D-EXCLUSIVITY for actor or pool argument `a` of `call` against the
/// callee's second fact set (question 272 (2); facts.rs ▸
/// Effects::foreign): in the second wording, a place the callee writes
/// not through a parameter that the argument's actor has within what the
/// parameter's type reaches; in the third, such a place the callee reads
/// when it writes that field through the parameter (question 737's
/// recommended reading, as question 524 (b) reads an `inout` argument).
/// A task is judged too: it copies a by-value argument, never an actor.
fn actor_overlap(
    program: &CheckedProgram<'_>,
    ctx: &Context<'_, '_>,
    b: &Body<'_>,
    call: &Call<'_>,
    a: &ActorArg<'_>,
    memo: &mut ActorMemo,
) -> Option<Diagnostic> {
    let e = ctx.callable(call.name)?;
    let actor = element(&a.ty)?;
    let protocol = parameter_protocol(&a.param_ty);
    let reaches = |t: &Target| reaches(program, t, actor, protocol);
    let (wrote, read) = memo
        .by_reach
        .entry((actor.clone(), protocol.map(str::to_owned)))
        .or_default();
    let (start, end) = call.node.range();
    let span = b.parse.span(start, end);
    // Actors' fields alone, so a callee chain over globals costs nothing
    // here; the fields written through the parameter only when a read
    // could need them; and each list read only once a memoized question
    // found what it names.
    if e.foreign.any_field_write(&reaches, wrote)
        && let Some(written) = e.foreign_field_writes().find(|t| reaches(t))
    {
        return Some(
            Diagnostic::from_catalog_also(
                Code::Exclusivity,
                span,
                &[
                    ("call", call.node.text()),
                    ("written", &written.to_string()),
                    ("callee", call.name),
                    ("beside", a.arg.text()),
                ],
            )
            .expect("08's second wording for D-EXCLUSIVITY"),
        );
    }
    if !e.foreign.any_field_read(&reaches, read) {
        return None;
    }
    let mut reads = e.foreign_field_reads().filter(|t| reaches(t)).peekable();
    reads.peek()?;
    let through: HashSet<&str> = e
        .writes_through(a.param)
        .filter_map(|(w, _)| field_name(w))
        .collect();
    let read = reads.find(|t| field_name(t).is_some_and(|f| through.contains(f)))?;
    Some(
        Diagnostic::from_catalog_alternative(
            Code::Exclusivity,
            1,
            span,
            &[
                ("call", call.node.text()),
                ("passed", a.arg.text()),
                ("callee", call.name),
                ("read", &read.to_string()),
            ],
        )
        .expect("08's third wording for D-EXCLUSIVITY"),
    )
}

/// The kind or protocol an actor or pool argument of type `ty` names an
/// actor of; None for a type that names none (Unknown).
fn element(ty: &Ty) -> Option<&Ty> {
    match ty {
        Ty::Optional(t) | Ty::Array(t, _) => element(t),
        Ty::Kind(_) | Ty::Protocol(_) => Some(ty),
        _ => None,
    }
}

/// The protocol an actor or pool parameter of type `ty` is typed with,
/// which bounds what it reaches: None for a kind, the whole actor.
fn parameter_protocol(ty: &Ty) -> Option<&str> {
    match ty {
        Ty::Optional(t) | Ty::Array(t, _) => parameter_protocol(t),
        Ty::Protocol(p) => Some(p),
        _ => None,
    }
}

/// The field a target names, for an actor's or a protocol's field.
fn field_name(t: &Target) -> Option<&str> {
    match t {
        Target::Field { field, .. } | Target::ProtocolField { field, .. } => Some(field),
        _ => None,
    }
}

/// Whether place `t` is a field of the actor `actor` (a kind or protocol
/// type) that a parameter typed with `protocol` reaches: through a
/// protocol only the protocol's fields and the root `Actor`'s, through a
/// kind the whole actor (03 ▸ Parameters ▸ Exclusivity; exclusivity.rs ▸
/// out_of_reach for the same bound between two arguments).
fn reaches(program: &CheckedProgram<'_>, t: &Target, actor: &Ty, protocol: Option<&str>) -> bool {
    let Some(field) = field_name(t) else {
        return false;
    };
    if let Some(p) = protocol {
        let in_protocol = program
            .symbols
            .protocols
            .get(p)
            .is_some_and(|fs| fs.iter().any(|f| f.name == field));
        if !in_protocol && crate::builtins::actor_field(field).is_none() {
            return false;
        }
    }
    actor_field(actor, field).is_some_and(|mine| overlaps(program, t, &mine))
}

/// Each argument of a body's calls bound to an `inout` parameter without
/// `&` (D-INOUT-UNMARKED) whose place the callee writes otherwise, with
/// that write, or else reads while writing through that parameter, with
/// that read: `&` before it would make the call D-EXCLUSIVITY by
/// [`check`]'s rule, so the elaborator withholds the fix (review rv59 F1;
/// 08 D-INOUT-UNMARKED, Revisions 192 and 216). A task takes no `inout`
/// (D-INOUT-IN-TASK).
pub(crate) fn lent_overlaps(
    program: &CheckedProgram<'_>,
    b: &Body<'_>,
    l: &Local<'_>,
    ctx: &Context<'_, '_>,
) -> Vec<(SourceRange, Lent)> {
    l.unmarked
        .iter()
        .filter_map(|p| {
            let callee = l.calls[p.call].name;
            let lent = match callee_write(program, ctx, callee, &p.target) {
                Some(w) => Lent::Written(w.clone()),
                None => Lent::Read(lent_read(program, ctx, callee, p.param, &p.target)?.clone()),
            };
            Some((SourceRange::of(b.file, p.arg), lent))
        })
        .collect()
}

/// What an `inout` argument, once marked, would overlap of its callee's
/// effects ([`lent_overlaps`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lent {
    /// A place the callee writes otherwise.
    Written(Target),
    /// A place the callee reads, and does not write otherwise, while it
    /// writes through the parameter.
    Read(Target),
}

/// The first place callable `callee` reads, its callees' reads included,
/// that overlaps `target`, when `callee` writes through its parameter
/// `param`, its callees' writes included: the third wording's half
/// (question 272 (1), question 524 (b)).
fn lent_read<'e>(
    program: &CheckedProgram<'_>,
    ctx: &'e Context<'_, '_>,
    callee: &str,
    param: &str,
    target: &Target,
) -> Option<&'e Target> {
    let e = ctx.callable(callee)?;
    if !e.param_writes.iter().any(|p| p == param) {
        return None;
    }
    e.reads().find(|r| overlaps(program, r, target))
}

/// The first place callable `callee` writes, its callees' writes included,
/// that overlaps `target`: D-EXCLUSIVITY's half against the callee's own
/// writes, which [`check`] reports and [`lent_overlaps`] foresees. None for
/// a callee whose facts are unknown.
fn callee_write<'e>(
    program: &CheckedProgram<'_>,
    ctx: &'e Context<'_, '_>,
    callee: &str,
    target: &Target,
) -> Option<&'e Target> {
    ctx.callable(callee)?
        .writes()
        .map(|(w, _)| w)
        .find(|w| overlaps(program, w, target))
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
