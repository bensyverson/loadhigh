//! The passes' core invariant, executable (lib.rs ▸ "What every pass
//! keeps"): after a pass, each script's and routine's sequence of effects
//! is the one before it, and [`optimize_checked`] reports the first pass,
//! unit and event where it is not. A test and debug check: `ldh build`
//! runs [`crate::optimize`], which does not look.
//!
//! # The normal form
//!
//! A unit's code is read as its **events along each path**: an event is an
//! op with an effect beyond its destination (a call's callee's, an `emit`,
//! a queue write, a spawn, a random draw, the other `State` and `Barrier`
//! ops of [`ops::effect`]) or a store to state (an op writing a place that
//! is no temporary and no private frame). [`effect_form`] says what an
//! event keeps (what it does, where it lands) and what it erases; each
//! choice is what some pass legitimately does:
//!
//! - **A read's value is erased, not that it happens.** `forward` and
//!   `fold` change the operand a value is read from, and `specialize`
//!   makes a read a constant: the value stored is not compared, only that,
//!   where and when it is stored. But what each op reads (every operand,
//!   a pointer's bytes, an array or a map an op reads by itself, the ops
//!   that store nothing the check sees, across the blocks and calls a run
//!   goes through) is kept in view, so a store is dropped as overwritten,
//!   or moved, only where no op between reads its bytes. A pass changes
//!   what an op reads and then drops the stores no read needs, so a read
//!   counts only where both programs make it (effect_graph.rs ▸ `held`).
//! - **Temporaries and private frames are erased.** They are the values
//!   that move (ops::Private).
//! - **A place is named by the bytes it reaches.** `absolute` makes a field
//!   at a fixed base its address; `specialize` and `forward` make a place
//!   through a pointer the place the pointer holds. The normal form does
//!   both to both programs, by the same facts the passes read.
//! - **Calls are expanded, in both.** `inline` replaces a call by the
//!   callee's body, a call it leaves is a call to that body, and
//!   `drop_uncalled` removes only a routine no call reaches: so a call is
//!   not an event but its callee's events, in place (effect_graph.rs).
//! - **Branches may narrow, to the arm fold takes.** `fold` replaces a
//!   test it knows by the arm it takes: the after path is that arm of the
//!   before branch, and only when fold, run on the before block with the
//!   before program's [`Known`], takes that arm (effect_graph.rs).
//! - **Stores to bytes apart may swap.** `fold`'s chain of adds
//!   (06 Revision 610) reorders two such stores, one of which reads the
//!   other's place (`a += 1; b = a + 2` as `b = a + 3; a += 1`), and merges
//!   two sums on one place (`x += 1; x += 2` as `x += 3`, or a constant
//!   then a sum as the constant it makes), which no one sees (no effect
//!   lies between them). `live` computes `x = t; x = x + b` in place where
//!   one store stood, which adds a store. A run of stores, wherever the
//!   blocks it crosses begin and end, is held to this: the before stores
//!   are the after's, in order, but where two swapped that may (apart,
//!   neither's place reading the other's bytes, or fold's chain); a store
//!   never moves past another event; one is dropped as overwritten only
//!   where no op after it, up to the later store, reads its bytes; and the
//!   after code has no store of a place but more of one the before stores.
//! - **A loop's back edge returns to the head it did.** A head is named by
//!   what the code does first from there, since inlining renumbers a
//!   callee's blocks.
//!
//! # What it does not see
//!
//! Values, so a pass that stores the wrong value, or moves a store across
//! the read of it in a callee with no effect of its own, is not caught: that
//! is the oracle's, with the ROM against the interpreter. Sums of constants
//! on one place are the one value it adds up, and only where every sum of
//! the run is of a constant: after `x += v`, the total is not known. Its
//! other blind spots:
//!
//! - an `x = x + v` stored twice where one was (the after code may have
//!   more stores of a place than the before, as `live` adds them, and
//!   cannot tell a lost update), and a store of the after code that a
//!   forwarded read made the only one of a place the before stored twice;
//! - a read of a place no fact resolves is held to reach any state; a
//!   read of a fixed place or of an offset from the base is taken not to
//!   reach a place through a pointer or a slot, nor a base offset an
//!   absolute address;
//! - two loop heads that start with the same events, up to a branch, a call
//!   or a return, are one head (effect_graph.rs ▸ `Sig`);
//! - a narrowing is as sound as the facts that justify it ([`Known`]).
//!
//! A unit of more than 200,000 blocks and continuations is not checked
//! ([`Checked::skipped`]); the walk and the comparison keep their own
//! stacks, so a long script is no risk to the thread's.
//!
//! # Trust
//!
//! The facts that name a place ([`Known`], forward's `Facts`) are the
//! passes' own analyses, so a wrong fact is a blind spot of this check;
//! what it holds a pass to is not to drop, add or reorder an event given
//! them.
//!
//! [`Known`]: crate::known::Known

use std::collections::HashMap;
use std::fmt;

use ldh_ir::lir::{BlockId, Program};

use crate::absolute::fixed_base;
use crate::effect_form::Ctx;
use crate::effect_graph::{Fail, Graph, NodeId, Unit};
use crate::effect_walk::{Arms, Builder};
use crate::inline::hardware_routines;
use crate::known::Known;
use crate::ops::Private;
use crate::{Passes, Step, drive};

/// An effect a pass dropped, added or moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The pass run that did it, when [`optimize_checked`] ran it.
    pub step: Option<Step>,
    /// The script or routine.
    pub unit: String,
    /// The block its paths start at, which a wait resumes at or the entry.
    pub block: Option<BlockId>,
    /// What differs.
    pub what: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(step) = self.step {
            write!(f, "{step}: ")?;
        }
        write!(f, "{}", self.unit)?;
        if let Some(b) = self.block {
            write!(f, ", the path from block {b}")?;
        }
        write!(f, ": {}", self.what)
    }
}

impl std::error::Error for Violation {}

/// What a check looked at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    /// Pass runs checked.
    pub steps: usize,
    /// Units compared, summed over the steps.
    pub units: usize,
    /// Units too large to normalize, left unchecked, each as the step
    /// that met it and its name.
    pub skipped: Vec<String>,
}

/// `p` rewritten by `passes` as [`crate::optimize`] rewrites it, each
/// pass run checked.
pub fn optimize_checked(p: &mut Program, passes: &Passes) -> Result<Checked, Violation> {
    let mut total = Checked::default();
    let mut known = None;
    drive(p, passes, &mut |step, p, run| {
        let before = p.clone();
        let changed = run(p);
        // A pass that left the program as it was kept every effect, and
        // the facts it held still hold.
        if known.is_some() && *p == before {
            total.steps += 1;
            return Ok(changed);
        }
        let (mut checked, after) = check_known(&before, p, known.take()).map_err(|mut v| {
            v.step = Some(step);
            v
        })?;
        known = Some(after);
        for s in &mut checked.skipped {
            *s = format!("{step}: {s}");
        }
        total.steps += 1;
        total.units += checked.units;
        total.skipped.extend(checked.skipped);
        Ok(changed)
    })?;
    Ok(total)
}

/// `pass` run on `p` and checked: for a pass of a test's own.
pub fn check_pass(p: &mut Program, pass: impl FnOnce(&mut Program)) -> Result<Checked, Violation> {
    let before = p.clone();
    pass(p);
    check_step(&before, p)
}

/// Whether `after` does what `before` does, event for event (the module's
/// doc says what that is). `before` and `after` are one program before
/// and after a pass: its scripts and the routines it keeps.
pub fn check_step(before: &Program, after: &Program) -> Result<Checked, Violation> {
    check_known(before, after, None).map(|(c, _)| c)
}

/// For each routine of `p`, whether a call of it is spliced into the walk
/// (effect_graph.rs): it is one block in `p` and in `other`, so that the
/// same call is read the same way on both sides when a pass makes a
/// routine's body several blocks (inlining into it).
fn splice_of(p: &Program, other: &Program) -> Vec<bool> {
    let mut there: HashMap<&str, bool> = HashMap::new();
    for r in &other.routines {
        let one = there.entry(&r.name).or_insert(true);
        *one &= r.blocks.len() == 1;
    }
    p.routines
        .iter()
        .map(|r| r.blocks.len() == 1 && there.get(r.name.as_str()).copied().unwrap_or(true))
        .collect()
}

/// [`check_step`], given what `before` says a pointer holds when the
/// last step found it, and giving what `after` says.
fn check_known(
    before: &Program,
    after: &Program,
    known_before: Option<Known>,
) -> Result<(Checked, Known), Violation> {
    let mut report = Checked {
        steps: 1,
        ..Checked::default()
    };
    let whole = |what: String| Violation {
        step: None,
        unit: "the program".to_owned(),
        block: None,
        what,
    };
    if before.scripts.len() != after.scripts.len()
        || before
            .scripts
            .iter()
            .zip(&after.scripts)
            .any(|(a, b)| a.name != b.name || a.entry != b.entry)
    {
        return Err(whole("the scripts are not the ones there were".to_owned()));
    }
    fn hardware(p: &Program) -> Vec<Option<&str>> {
        hardware_routines(p)
            .into_iter()
            .map(|r| p.routines.get(r).map(|r| r.name.as_str()))
            .collect()
    }
    if hardware(before) != hardware(after) {
        return Err(whole(
            "the routines the hardware layer calls are not the ones it called".to_owned(),
        ));
    }
    let private = Private::of(before);
    let known_before = known_before.unwrap_or_else(|| Known::of(before, &private));
    let known = [known_before, Known::of(after, &private)];
    let splice = [splice_of(before, after), splice_of(after, before)];
    let mut g = Graph::default();
    let scripts = before.scripts.iter().map(|s| (true, &s.name, &s.blocks));
    let routines = before.routines.iter().map(|r| (false, &r.name, &r.blocks));
    let arms: Arms<'_> = scripts
        .chain(routines)
        .map(|(script, name, blocks)| {
            let takes = blocks
                .iter()
                .map(|b| crate::fold::takes(b, &known[0], &private))
                .collect();
            ((script, name.as_str()), takes)
        })
        .collect();
    let mut units: Vec<(Unit, Unit)> = (0..before.scripts.len())
        .map(|s| (Unit::Script(s), Unit::Script(s)))
        .collect();
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    for (r, routine) in after.routines.iter().enumerate() {
        by_name.entry(&routine.name).or_default().push(r);
    }
    for (r, routine) in before.routines.iter().enumerate() {
        if let Some(list) = by_name.get_mut(routine.name.as_str())
            && !list.is_empty()
        {
            units.push((Unit::Routine(r), Unit::Routine(list.remove(0))));
        }
    }
    for (b, a) in units {
        let name = |p: &Program, u: Unit| match u {
            Unit::Script(s) => format!("script `{}`", p.scripts[s].name),
            Unit::Routine(r) => format!("routine `{}`", p.routines[r].name),
        };
        let unit_name = name(before, b);
        let violation = |block, what: String| Violation {
            step: None,
            unit: unit_name.clone(),
            block,
            what,
        };
        let (bb, ab) = match (b, a) {
            (Unit::Script(s), _) => (&before.scripts[s].blocks, &after.scripts[s].blocks),
            (Unit::Routine(r), Unit::Routine(q)) => {
                (&before.routines[r].blocks, &after.routines[q].blocks)
            }
            _ => unreachable!("units pair like with like"),
        };
        if ab.len() < bb.len() {
            return Err(violation(
                None,
                format!("it has {} blocks where there were {}", ab.len(), bb.len()),
            ));
        }
        let base = match b {
            Unit::Script(s) => fixed_base(before, &before.scripts[s]),
            Unit::Routine(_) => None,
        };
        let walk = |g: &mut Graph, p: &Program, u: Unit, side: usize| {
            let ctx = Ctx {
                private: &private,
                known: [&known[0], &known[1]],
                base,
                splice: &splice[side],
                justify: side == 0,
                arms: &arms,
            };
            let mut builder = Builder::new(g, p, ctx);
            (0..bb.len())
                .map(|root| builder.root(u, root))
                .collect::<Result<Vec<NodeId>, Fail>>()
                .map_err(|f| (["before", "after"][side].to_owned(), f))
        };
        let nodes = |g: &mut Graph| {
            g.begin_unit();
            Ok((walk(g, before, b, 0)?, walk(g, after, a, 1)?))
        };
        let (nb, na) = match nodes(&mut g) {
            Ok(n) => n,
            Err((_, Fail::TooBig)) => {
                report.skipped.push(unit_name);
                continue;
            }
            Err((side, Fail::Dangling(what))) => {
                return Err(violation(None, format!("in the code {side}: {what}")));
            }
        };
        report.units += 1;
        for (root, (&nb, &na)) in nb.iter().zip(&na).enumerate() {
            if !g.refines(na, nb) {
                let d = g.diverge(na, nb);
                return Err(violation(
                    Some(root),
                    format!(
                        "after {} matching events, the unoptimized code goes on with {} \
                         and the optimized with {}",
                        d.at, d.before, d.after
                    ),
                ));
            }
        }
    }
    let [_, known_after] = known;
    Ok((report, known_after))
}
