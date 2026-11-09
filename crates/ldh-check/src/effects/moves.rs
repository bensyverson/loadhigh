//! Whether the D-PROC-IN-EXPRESSION hoist may move a call, with everything
//! its arguments evaluate, ahead of the rest of its statement: the call
//! moves together with its arguments' reads and nested calls, so nothing
//! the statement evaluates before the call may read what the moved events
//! write, or write what they read or write, and nothing on either side may
//! have effects the checker cannot see.
//!
//! A callee's write through a parameter (`inout`, or an actor reference)
//! is not mapped to the caller's argument (facts.rs ▸ Target::Param): it
//! is read as a write of anything, so the hoist is withheld against any
//! effect before it. A withheld fix costs convenience; a wrong one changes
//! the program.
//!
//! Linear in the statement's events: one pass finds where each place is
//! first read and first written, each event gets the earliest index it
//! conflicts with, and a call may move when no event it moves conflicts
//! with one before its first.

use std::collections::HashMap;

use super::calls::{Call, Callee};
use super::facts::{Device, Effects, Target};
use super::site::Event;

/// What one event does.
#[derive(Default)]
struct Access<'e> {
    reads: Vec<&'e Target>,
    writes: Vec<&'e Target>,
    /// Reads a local or parameter, which a callee can write only through
    /// a parameter.
    reads_local: bool,
    /// Writes through a parameter: anything an argument can reach.
    writes_any: bool,
    /// Has effects the checker cannot see.
    unknown: bool,
}

impl Access<'_> {
    fn any(&self) -> bool {
        !self.reads.is_empty()
            || !self.writes.is_empty()
            || self.reads_local
            || self.writes_any
            || self.unknown
    }
}

const RANDOM: Target = Target::Device(Device::Random);

fn access<'e>(
    e: &'e Event,
    calls: &[Call<'_>],
    callable: &impl Fn(&str) -> Option<&'e Effects>,
) -> Access<'e> {
    match e {
        Event::Read(t) => Access {
            reads: vec![t],
            ..Access::default()
        },
        Event::ReadLocal => Access {
            reads_local: true,
            ..Access::default()
        },
        Event::Write(t) => Access {
            writes: vec![t],
            ..Access::default()
        },
        Event::Call(i) => call_access(&calls[*i], callable),
        Event::Unknown => Access {
            unknown: true,
            ..Access::default()
        },
    }
}

/// A callee's own effects. A built-in's writes are the statement's Write
/// events after its call; `rand` is the one a hoist moves.
fn call_access<'e>(call: &Call<'_>, callable: &impl Fn(&str) -> Option<&'e Effects>) -> Access<'e> {
    match call.callee {
        Callee::User(_) => match callable(call.name) {
            Some(e) => {
                let (params, writes): (Vec<&Target>, Vec<&Target>) = e
                    .writes
                    .iter()
                    .map(|(t, _)| t)
                    .partition(|t| matches!(t, Target::Param(_)));
                Access {
                    reads: e.reads.iter().collect(),
                    writes,
                    reads_local: false,
                    writes_any: !params.is_empty(),
                    unknown: !e.complete,
                }
            }
            None => Access {
                unknown: true,
                ..Access::default()
            },
        },
        Callee::Builtin if call.name == "rand" => Access {
            writes: vec![&RANDOM],
            ..Access::default()
        },
        Callee::Builtin => Access::default(),
        Callee::Unknown => Access {
            unknown: true,
            ..Access::default()
        },
    }
}

/// For each of `moved` (indices into `calls`, all in the statement whose
/// events are `events`, in walk order), whether its call and arguments
/// may run before the events ahead of its first.
pub(crate) fn movable<'e>(
    events: &'e [Event],
    calls: &[Call<'_>],
    moved: &[usize],
    callable: impl Fn(&str) -> Option<&'e Effects>,
) -> Vec<bool> {
    let acc: Vec<Access<'e>> = events.iter().map(|e| access(e, calls, &callable)).collect();
    let none = usize::MAX;
    let mut first_read: HashMap<&Target, usize> = HashMap::new();
    let mut first_write: HashMap<&Target, usize> = HashMap::new();
    let (mut first_any, mut first_writes_any, mut first_unknown) = (none, none, none);
    for (k, a) in acc.iter().enumerate() {
        for t in &a.reads {
            first_read.entry(*t).or_insert(k);
        }
        for t in &a.writes {
            first_write.entry(*t).or_insert(k);
        }
        if a.any() {
            first_any = first_any.min(k);
        }
        if a.writes_any {
            first_writes_any = first_writes_any.min(k);
        }
        if a.unknown {
            first_unknown = first_unknown.min(k);
        }
    }
    let at = |m: &HashMap<&Target, usize>, t: &Target| m.get(t).copied().unwrap_or(none);
    // The earliest event each one conflicts with (itself included, which
    // is never before a call that moves it).
    let conflict: Vec<usize> = acc
        .iter()
        .map(|a| {
            let mut c = none;
            for t in &a.writes {
                c = c.min(at(&first_read, t)).min(at(&first_write, t));
            }
            for t in &a.reads {
                c = c.min(at(&first_write, t));
            }
            if a.writes_any || a.unknown {
                c = c.min(first_any);
            }
            if a.any() {
                c = c.min(first_writes_any).min(first_unknown);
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
