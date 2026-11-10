//! Facts that travel up the call graph: the callables that reach a body
//! with some property through their calls. Linear in the calls: each
//! callable enters the set once, and each call is followed from it once.

use std::collections::{HashMap, HashSet};

use super::body::{Body, BodyKind};
use super::calls::{Call, Callee};
use super::local::Local;
use crate::symbols::Def;

/// The callables whose own body satisfies `seed`, and every callable
/// that calls one of them by a call `follow` accepts, transitively.
fn reach<'a>(
    bodies: &[Body<'a>],
    locals: &[Local<'a>],
    calls: &HashMap<&'a str, Vec<(usize, usize)>>,
    seed: impl Fn(&Body<'a>, &Local<'a>) -> bool,
    follow: impl Fn(&Body<'a>, &Call<'a>) -> bool,
) -> HashSet<&'a str> {
    let callable = |b: &Body<'_>| matches!(b.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task);
    let mut out = HashSet::new();
    let mut work = Vec::new();
    for (b, l) in bodies.iter().zip(locals) {
        if callable(b) && seed(b, l) && out.insert(b.name) {
            work.push(b.name);
        }
    }
    while let Some(name) = work.pop() {
        for &(b, ci) in calls.get(name).into_iter().flatten() {
            let caller = &bodies[b];
            if callable(caller) && follow(caller, &locals[b].calls[ci]) && out.insert(caller.name) {
                work.push(caller.name);
            }
        }
    }
    out
}

/// The callables that call, directly or through their callees, a callee
/// whose facts are unknown (a member of a `std` module ldh-std does not
/// embed, a provisional name).
pub(crate) fn unknown_callees<'a>(
    bodies: &[Body<'a>],
    locals: &[Local<'a>],
    calls: &HashMap<&'a str, Vec<(usize, usize)>>,
) -> HashSet<&'a str> {
    reach(
        bodies,
        locals,
        calls,
        |_, l| l.calls.iter().any(|c| c.callee == Callee::Unknown),
        |_, _| true,
    )
}

/// The fns that write a place the facts cannot name, themselves or
/// through a fn they call (a proc call makes a fn impure by itself).
pub(crate) fn unplaced_fns<'a>(
    bodies: &[Body<'a>],
    locals: &[Local<'a>],
    calls: &HashMap<&'a str, Vec<(usize, usize)>>,
) -> HashSet<&'a str> {
    reach(
        bodies,
        locals,
        calls,
        |b, l| b.kind == BodyKind::Fn && !l.unplaced.is_empty(),
        |b, c| b.kind == BodyKind::Fn && c.callee == Callee::User(Def::Fn),
    )
}
