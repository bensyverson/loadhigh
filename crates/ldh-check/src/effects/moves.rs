//! Whether the D-PROC-IN-EXPRESSION hoist may move a call, with everything
//! its arguments evaluate, ahead of the rest of its statement: the call
//! moves together with its arguments' reads and nested calls, so nothing
//! the statement evaluates before the call may read what the moved events
//! write, or write what they read or write, and nothing on either side may
//! have effects the checker cannot see.
//!
//! Why that is enough: every read and write a statement's evaluation can
//! make is an event (local.rs) or in a callee's facts, spelled one way per
//! place (storage.rs), or else the event or the facts say Unknown. Two
//! spellings of one place remain, and both are related here: a field
//! through a protocol reference (`ProtocolField`) is any conforming kind's
//! field of that name, so it conflicts with every field of that name. A
//! callee's `inout` writes are its caller's `&place` events, within the
//! call's range. A callee that can stop the trail (`goto`) or run other
//! bodies at once (`emit`, which enters handlers at the statement) is
//! treated as unknown: what follows it may not run, or runs after effects
//! no fact lists.
//!
//! Linear in the statement's events: one pass finds where each place is
//! first read and first written, each event gets the earliest index it
//! conflicts with, and a call may move when no event it moves conflicts
//! with one before its first.

use std::collections::HashMap;

use super::calls::{Call, Callee};
use super::facts::{Device, Effects, Target};
use super::site::Event;

/// A place an event touches: beyond the body's locals, or one of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key<'e> {
    Target(&'e Target),
    Local(&'e str),
}

impl<'e> Key<'e> {
    /// The field's name, for a field of an actor or scene, and whether it
    /// was reached through a protocol.
    fn field(self) -> Option<(&'e str, bool)> {
        match self {
            Key::Target(Target::Field { field, .. }) => Some((field, false)),
            Key::Target(Target::ProtocolField { field, .. }) => Some((field, true)),
            _ => None,
        }
    }
}

/// What one event does.
#[derive(Default)]
struct Access<'e> {
    reads: Vec<Key<'e>>,
    writes: Vec<Key<'e>>,
    /// Has effects the checker cannot see.
    unknown: bool,
}

impl Access<'_> {
    fn any(&self) -> bool {
        !self.reads.is_empty() || !self.writes.is_empty() || self.unknown
    }
}

const RANDOM: Target = Target::Device(Device::Random);

fn access<'e>(
    e: &'e Event,
    calls: &[Call<'_>],
    callable: &impl Fn(&Call<'_>) -> Option<&'e Effects>,
) -> Access<'e> {
    let one = |k| vec![k];
    match e {
        Event::Read(t) => Access {
            reads: one(Key::Target(t)),
            ..Access::default()
        },
        Event::ReadLocal(n) => Access {
            reads: one(Key::Local(n)),
            ..Access::default()
        },
        Event::Write(t) => Access {
            writes: one(Key::Target(t)),
            ..Access::default()
        },
        Event::WriteLocal(n) => Access {
            writes: one(Key::Local(n)),
            ..Access::default()
        },
        Event::Call(i) => call_access(&calls[*i], callable),
        Event::Unknown => Access {
            unknown: true,
            ..Access::default()
        },
    }
}

/// A callee's own effects, a left-out default's included (starts.rs). A built-in's are the statement's events after
/// its call; `rand` is the one a hoist moves, so its write is here too. A
/// callee's `inout` writes (`Param`) are its caller's events.
fn call_access<'e>(
    call: &Call<'_>,
    callable: &impl Fn(&Call<'_>) -> Option<&'e Effects>,
) -> Access<'e> {
    let unknown = Access {
        unknown: true,
        ..Access::default()
    };
    match call.callee {
        Callee::User(_) | Callee::Default(_) => match callable(call) {
            Some(e) => {
                let mine = |t: &&Target| !matches!(t, Target::Param(_));
                let barrier = e
                    .writes()
                    .any(|(t, _)| matches!(t, Target::Device(Device::Scene | Device::Events)));
                Access {
                    reads: e.reads().filter(mine).map(Key::Target).collect(),
                    writes: e
                        .writes()
                        .map(|(t, _)| t)
                        .filter(mine)
                        .map(Key::Target)
                        .collect(),
                    unknown: !e.complete || barrier,
                }
            }
            None => unknown,
        },
        Callee::Builtin if matches!(call.name, "rand" | crate::effects::facts::RESEED) => Access {
            writes: vec![Key::Target(&RANDOM)],
            ..Access::default()
        },
        // A ring method's write is an event within the call's range
        // (local_methods.rs), so it moves with the call.
        Callee::Builtin | Callee::Ring => Access::default(),
        Callee::Unknown => unknown,
    }
}

/// Whether [`access`] of `e` would be [`Access::any`], in time
/// independent of what a callee reaches: a callee's reads and writes but
/// its own `inout` parameters' are any, and its barrier is a write.
fn has_access<'e>(
    e: &'e Event,
    calls: &[Call<'_>],
    callable: &impl Fn(&Call<'_>) -> Option<&'e Effects>,
) -> bool {
    let Event::Call(i) = e else {
        return true;
    };
    let call = &calls[*i];
    match call.callee {
        Callee::User(_) | Callee::Default(_) => callable(call).is_none_or(|e| {
            !e.complete || e.closed.writes_beyond_params() || e.closed.reads_beyond_params()
        }),
        Callee::Builtin => matches!(call.name, "rand" | crate::effects::facts::RESEED),
        Callee::Ring => false,
        Callee::Unknown => true,
    }
}

/// The first index at which each key is read or written.
#[derive(Default)]
struct Firsts<'e> {
    exact: HashMap<Key<'e>, usize>,
    /// Every actor or scene field, by name.
    by_name: HashMap<&'e str, usize>,
    /// Every field reached through a protocol, by name.
    by_protocol: HashMap<&'e str, usize>,
}

impl<'e> Firsts<'e> {
    fn note(&mut self, k: Key<'e>, at: usize) {
        self.exact.entry(k).or_insert(at);
        if let Some((f, protocol)) = k.field() {
            self.by_name.entry(f).or_insert(at);
            if protocol {
                self.by_protocol.entry(f).or_insert(at);
            }
        }
    }

    /// The first index whose key may be the same place as `k`.
    fn first(&self, k: Key<'e>) -> usize {
        let named = |m: &HashMap<&str, usize>, f: &str| m.get(f).copied().unwrap_or(usize::MAX);
        let exact = self.exact.get(&k).copied().unwrap_or(usize::MAX);
        match k.field() {
            Some((f, true)) => exact.min(named(&self.by_name, f)),
            Some((f, false)) => exact.min(named(&self.by_protocol, f)),
            None => exact,
        }
    }
}

/// For each of `moved` (indices into `calls`, all in the statement whose
/// events are `events`, in walk order), whether its call and arguments
/// may run before the events ahead of its first.
pub(crate) fn movable<'e>(
    events: &'e [Event],
    calls: &[Call<'_>],
    moved: &[usize],
    callable: impl Fn(&Call<'_>) -> Option<&'e Effects>,
) -> Vec<bool> {
    let none = usize::MAX;
    // A call with no access before its first moves, whatever it touches,
    // and that is known without listing any callee's whole closed sets,
    // which a chain of such calls would list at every link (review rv161
    // F7).
    let first_access = events
        .iter()
        .position(|e| has_access(e, calls, &callable))
        .unwrap_or(none);
    if moved.iter().all(|&m| calls[m].site.start <= first_access) {
        return vec![true; moved.len()];
    }
    let acc: Vec<Access<'e>> = events.iter().map(|e| access(e, calls, &callable)).collect();
    let mut read = Firsts::default();
    let mut written = Firsts::default();
    let (mut first_any, mut first_unknown) = (none, none);
    for (k, a) in acc.iter().enumerate() {
        for &t in &a.reads {
            read.note(t, k);
        }
        for &t in &a.writes {
            written.note(t, k);
        }
        if a.any() {
            first_any = first_any.min(k);
        }
        if a.unknown {
            first_unknown = first_unknown.min(k);
        }
    }
    // The earliest event each one conflicts with (itself included, which
    // is never before a call that moves it).
    let conflict: Vec<usize> = acc
        .iter()
        .map(|a| {
            let mut c = none;
            for &t in &a.writes {
                c = c.min(read.first(t)).min(written.first(t));
            }
            for &t in &a.reads {
                c = c.min(written.first(t));
            }
            if a.unknown {
                c = c.min(first_any);
            }
            if a.any() {
                c = c.min(first_unknown);
            }
            c
        })
        .collect();
    // The calls' event ranges nest or are disjoint, and walk order sorts
    // them by start with an outer call before the calls in its arguments,
    // so one pass with a stack of open ranges finds each range's earliest
    // conflict.
    let mut out = vec![false; moved.len()];
    let mut open: Vec<(usize, usize)> = Vec::new(); // (index into moved, earliest)
    let mut next = 0;
    for (k, &c) in conflict.iter().enumerate() {
        while next < moved.len() && calls[moved[next]].site.start == k {
            open.push((next, none));
            next += 1;
        }
        if let Some(top) = open.last_mut() {
            top.1 = top.1.min(c);
        }
        while let Some(&(m, earliest)) = open.last() {
            if calls[moved[m]].site.end != k {
                break;
            }
            open.pop();
            out[m] = earliest >= calls[moved[m]].site.start;
            if let Some(top) = open.last_mut() {
                top.1 = top.1.min(earliest);
            }
        }
    }
    out
}
