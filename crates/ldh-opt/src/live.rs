//! Liveness of the bytes the passes track (temporaries and private
//! frames, ops.rs) over one script's or routine's blocks, and what it
//! allows: an op whose only effect is a store no later read needs is
//! removed; a value computed into a dead place only to be copied on is
//! computed into the copy's destination; and a call or `emit` keeps only
//! the temporaries live across it.
//!
//! At the end of a script's turn nothing tracked is live (no temporary
//! lives across a wait, and a routine's frame never outlives its call);
//! at a routine's `return`, every frame byte live after some call of it
//! ([`call_exits`]): its `ret`, where a caller reads it, and any other
//! frame's byte it may write, as when specialization renames its store
//! through an `inout` pointer as a store to its caller's local (review
//! rv139 F1). A call reads what its callee reads before writing it
//! ([`Calls`]: its arguments, and such a local), and nothing else
//! tracked: a routine stores into each frame it calls before the call
//! reads it.

use std::collections::BTreeSet;

use ldh_ir::lir::{Block, Cond, FrameSpan, Op, Operand, Program, Term};

use crate::ops::{self, Effect, Loc, Private, memory, tracked};

pub(crate) type Live = BTreeSet<Loc>;

/// One cleaning of `blocks`, `exit` live at a `return`; whether anything
/// changed.
pub(crate) fn clean(blocks: &mut [Block], exit: &Live, private: &Private, calls: &Calls) -> bool {
    let live_in = live_ins(blocks, exit, private, calls);
    let mut changed = false;
    for b in blocks.iter_mut() {
        let out = live_out(&b.term, &live_in, exit);
        changed |= sweep(b, out.clone(), private, calls);
        let after = afters(b, out, private, calls);
        changed |= coalesce(b, &after, private);
    }
    changed
}

/// The frame bytes live after each call in `blocks` (`exit` live at a
/// `return`), added to `exits` by callee: the bytes the callee's
/// `return`s must leave. Not only its own frame's: a callee may write
/// another frame's bytes by name (specialization renames a store through
/// a pointer that always points at the caller's local as that local,
/// and forwarding then drops the `Addr` that exposed it), so a byte its
/// caller reads after the call must stay live at its `return` whatever
/// frame it lies in. A byte it never writes costs it nothing there.
pub(crate) fn call_exits(
    blocks: &[Block],
    exit: &Live,
    private: &Private,
    calls: &Calls,
    exits: &mut [Live],
) {
    let live_in = live_ins(blocks, exit, private, calls);
    for b in blocks {
        let after = afters(b, live_out(&b.term, &live_in, exit), private, calls);
        for (op, live) in b.ops.iter().zip(&after) {
            if let Op::Call { routine, .. } = op
                && let Some(e) = exits.get_mut(*routine)
            {
                // Not temporaries: the call saves those read after it.
                e.extend(live.iter().filter(|l| matches!(l, Loc::Mem(_))));
            }
        }
    }
}

/// A `bool` set from a byte's truth (`d = s != 0`) that only tests of its
/// truth read becomes a copy of the byte: `if d` holds when `s` is not 0
/// either way. Only a temporary or a private frame byte that no call
/// reads as an argument and no caller reads after a `return` (`exit`,
/// which holds a caller's local the routine sets by name, [`call_exits`]),
/// so the byte's other value is seen by those tests alone. Whether anything
/// changed.
pub(crate) fn truthy_only(
    blocks: &mut [Block],
    exit: &Live,
    private: &Private,
    calls: &Calls,
) -> bool {
    let mut changed = false;
    for b in 0..blocks.len() {
        for i in 0..blocks[b].ops.len() {
            let Op::Set {
                dst,
                cond: Cond::Truthy(s),
            } = &blocks[b].ops[i]
            else {
                continue;
            };
            if s.ty().bytes() != 1 || dst.ty().bytes() != 1 {
                continue;
            }
            let Some(locs) = tracked(dst, private) else {
                continue;
            };
            let [loc] = locs[..] else {
                continue;
            };
            if exit.contains(&loc)
                || called(blocks, calls, loc)
                || !only_tested(blocks, (b, i), dst, loc, private)
            {
                continue;
            }
            let (d, s) = (dst.clone(), s.clone());
            blocks[b].ops[i] = Op::Copy {
                dst: retyped(&d, s.ty()),
                src: s,
            };
            changed = true;
        }
    }
    changed
}

/// `o` read as `ty`, a type of its width.
fn retyped(o: &Operand, ty: ldh_tables::Scalar) -> Operand {
    match *o {
        Operand::Tmp { index, .. } => Operand::Tmp { index, ty },
        Operand::Abs { address, .. } => Operand::Abs { address, ty },
        ref other => other.clone(),
    }
}

/// Whether a call in `blocks` reads `loc` as an argument.
fn called(blocks: &[Block], calls: &Calls, loc: Loc) -> bool {
    blocks.iter().flat_map(|b| &b.ops).any(|op| match op {
        Op::Call { routine, .. } => calls
            .entries
            .get(*routine)
            .and_then(Option::as_ref)
            .is_none_or(|e| e.contains(&loc)),
        _ => false,
    })
}

/// Whether every read of `loc` in `blocks`, but op `at`'s (the set
/// itself), is a test of `d`'s truth.
fn only_tested(
    blocks: &[Block],
    at: (usize, usize),
    d: &Operand,
    loc: Loc,
    private: &Private,
) -> bool {
    let reads_loc = |o: &Operand| tracked(o, private).is_some_and(|l| l.contains(&loc));
    let cond_ok = |c: &Cond| -> bool {
        fn walk(c: &Cond, d: &Operand, f: &dyn Fn(&Operand) -> bool) -> bool {
            match c {
                Cond::Truthy(o) => o == d || !f(o),
                Cond::Compare { a, b, .. } => !f(a) && !f(b),
                Cond::Button { .. } => true,
                Cond::Not(c) => walk(c, d, f),
            }
        }
        walk(c, d, &reads_loc)
    };
    blocks.iter().enumerate().all(|(bi, b)| {
        let term_ok = match &b.term {
            Term::If { cond, .. } => cond_ok(cond),
            _ => true,
        };
        term_ok
            && b.ops.iter().enumerate().all(|(i, op)| {
                (bi, i) == at
                    || match op {
                        Op::Set { cond, .. } => cond_ok(cond),
                        _ => !ops::reads(op).into_iter().any(reads_loc),
                    }
            })
    })
}

/// What each routine reads of the tracked bytes before it writes them:
/// live at its entry with nothing live at its `return`s (no routine
/// reads its own `ret`), each found with its callees' already known.
pub(crate) struct Calls {
    entries: Vec<Option<Live>>,
}

impl Calls {
    /// What routine `r` reads before writing it; None when not known.
    pub(crate) fn entry_of(&self, r: usize) -> Option<&Live> {
        self.entries.get(r).and_then(Option::as_ref)
    }

    pub(crate) fn of(p: &Program, private: &Private) -> Calls {
        let mut calls = Calls {
            entries: vec![None; p.routines.len()],
        };
        for r in crate::inline::callee_first(p) {
            let routine = &p.routines[r];
            let live_in = live_ins(&routine.blocks, &Live::new(), private, &calls);
            calls.entries[r] = live_in.get(routine.entry).cloned();
        }
        calls
    }
}

fn frame_locs(f: FrameSpan, private: &Private) -> Live {
    (f.address..f.address.saturating_add(f.bytes))
        .filter(|a| private.contains(*a))
        .map(Loc::Mem)
        .collect()
}

fn successors(t: &Term) -> Vec<usize> {
    match t {
        Term::Goto(b) => vec![*b],
        Term::If {
            then, otherwise, ..
        } => vec![*then, *otherwise],
        // `wait until` enters its test block at once.
        Term::WaitUntil { cond, .. } => vec![*cond],
        Term::ForPool { body, done, .. } | Term::ForNext { body, done, .. } => vec![*body, *done],
        _ => Vec::new(),
    }
}

fn live_out(t: &Term, live_in: &[Live], exit: &Live) -> Live {
    let mut out: Live = successors(t)
        .into_iter()
        .filter_map(|s| live_in.get(s))
        .flatten()
        .copied()
        .collect();
    if matches!(t, Term::Return) {
        out.extend(exit.iter().copied());
    }
    out
}

/// The terminator's own reads, added to what is live past it.
fn term_uses(t: &Term, private: &Private, live: &mut Live) {
    for o in ops::term_reads(t) {
        uses(o, private, live);
    }
}

/// The bytes reading `o` needs: its own, and a pointer's it goes through.
fn uses(o: &Operand, private: &Private, live: &mut Live) {
    if let Some(locs) = tracked(o, private) {
        live.extend(locs);
    }
    if let Operand::Ind { ptr, .. } = o {
        live.extend(ops::ptr_locs(*ptr, private));
    }
}

/// Live before `op`, from live after it.
fn step(op: &Op, live: &mut Live, private: &Private, calls: &Calls) {
    match op {
        Op::Call { routine, .. } => {
            match calls.entries.get(*routine).and_then(Option::as_ref) {
                Some(reads) => live.extend(reads.iter().copied()),
                None => {
                    if let Some(f) = private.frame(*routine) {
                        live.extend(frame_locs(f, private));
                    }
                }
            }
            return;
        }
        Op::Emit { .. } | Op::Fork { .. } | Op::Abort { .. } => return,
        op if op.walks() => return,
        _ => {}
    }
    for w in ops::writes(op) {
        if let Some(locs) = tracked(&w, private) {
            for l in locs {
                live.remove(&l);
            }
        }
    }
    for o in ops::reads(op) {
        uses(o, private, live);
    }
    for p in ops::pointers(op) {
        live.extend(ops::ptr_locs(p, private));
    }
    // A stored text's place is read by its piece, not by an operand: mark
    // its bytes so the store that fills it stays (PkkxZK).
    for a in ops::text_places(op) {
        for loc in a..a.saturating_add(ops::TEXT_BYTES) {
            if private.contains(loc) {
                live.insert(Loc::Mem(loc));
            }
        }
    }
}

/// What is live at block `entry` of `blocks`, `exit` live at a `return`.
pub(crate) fn live_at(
    blocks: &[Block],
    entry: usize,
    exit: &Live,
    private: &Private,
    calls: &Calls,
) -> Live {
    live_ins(blocks, exit, private, calls)
        .get(entry)
        .cloned()
        .unwrap_or_default()
}

fn live_ins(blocks: &[Block], exit: &Live, private: &Private, calls: &Calls) -> Vec<Live> {
    let mut live_in = vec![Live::new(); blocks.len()];
    loop {
        let mut changed = false;
        for b in (0..blocks.len()).rev() {
            let mut live = live_out(&blocks[b].term, &live_in, exit);
            term_uses(&blocks[b].term, private, &mut live);
            for op in blocks[b].ops.iter().rev() {
                step(op, &mut live, private, calls);
            }
            if live != live_in[b] {
                live_in[b] = live;
                changed = true;
            }
        }
        if !changed {
            return live_in;
        }
    }
}

/// Live after each op of `b`, given live after its last.
fn afters(b: &Block, mut out: Live, private: &Private, calls: &Calls) -> Vec<Live> {
    term_uses(&b.term, private, &mut out);
    let mut v = vec![Live::new(); b.ops.len()];
    for (i, op) in b.ops.iter().enumerate().rev() {
        v[i] = out.clone();
        step(op, &mut out, private, calls);
    }
    v
}

/// The dead stores of `b` removed, and each call's kept temporaries cut
/// to the live ones; whether anything changed.
fn sweep(b: &mut Block, out: Live, private: &Private, calls: &Calls) -> bool {
    let after = afters(b, out, private, calls);
    let mut changed = false;
    let mut keep = Vec::with_capacity(b.ops.len());
    for (op, live) in b.ops.drain(..).zip(after) {
        if ops::effect(&op) == Effect::None && dead(&op, &live, private) {
            changed = true;
            continue;
        }
        let mut op = op;
        changed |= crate::kept::trim(&mut op, &live);
        keep.push(op);
    }
    b.ops = keep;
    changed
}

/// Whether every byte `op` writes is tracked and dead after it.
fn dead(op: &Op, live: &Live, private: &Private) -> bool {
    let writes = ops::writes(op);
    !writes.is_empty()
        && writes
            .iter()
            .all(|w| tracked(w, private).is_some_and(|locs| locs.iter().all(|l| !live.contains(l))))
}

/// Op `j` that wholly computes `s` (a def the backend can aim anywhere).
fn defines(op: &Op, s: &Operand) -> bool {
    matches!(
        op,
        Op::Copy { dst, .. } | Op::Bin { dst, .. } | Op::Cast { dst, .. } | Op::Set { dst, .. }
            | Op::PropsAt { dst, .. } | Op::TileAt { dst, .. }
        if dst == s
    )
}

/// The last op of `ops` that computes `s` from other values, past which
/// `ops` only read `s` or update it in place (`s = s + 1`, a shift).
fn def_of(ops: &[Op], s: &Operand) -> Option<usize> {
    for (k, op) in ops.iter().enumerate().rev() {
        if !ops::writes(op).iter().any(|w| w == s) {
            continue;
        }
        if ops::reads(op).contains(&s) {
            continue;
        }
        return defines(op, s).then_some(k);
    }
    None
}

/// `s = …; … s …; d = s`, `s` dead after, becomes `d = …; … d …`.
fn coalesce(b: &mut Block, after: &[Live], private: &Private) -> bool {
    for i in (0..b.ops.len()).rev() {
        let Op::Copy { dst: d, src: s } = &b.ops[i] else {
            continue;
        };
        let (d, s) = (d.clone(), s.clone());
        let Some(s_locs) = tracked(&s, private) else {
            continue;
        };
        if s_locs.iter().any(|l| after[i].contains(l)) || touches(&d, &s, private) {
            continue;
        }
        let Some(j) = def_of(&b.ops[..i], &s) else {
            continue;
        };
        if !(j + 1..i).all(|k| in_range_ok(&b.ops[k], &s, &d, private))
            || !def_ok(&b.ops[j], &d, private)
        {
            continue;
        }
        for op in &mut b.ops[j..i] {
            ops::all_mut(op, &mut |o| {
                if *o == s {
                    *o = d.clone();
                }
            });
        }
        b.ops.remove(i);
        return true;
    }
    false
}

/// Whether `a` and `b` may share a byte, or one is read through a pointer
/// the other holds.
fn touches(a: &Operand, b: &Operand, private: &Private) -> bool {
    let through = |x: &Operand, y: &Operand| {
        matches!(x, Operand::Ind { ptr, .. }
            if tracked(y, private).is_some_and(|v| ops::ptr_locs(*ptr, private).iter().any(|l| v.contains(l))))
    };
    if through(a, b) || through(b, a) {
        return true;
    }
    match (a, b) {
        (Operand::Abs { .. } | Operand::Tmp { .. }, Operand::Abs { .. } | Operand::Tmp { .. }) => {
            span_overlap(a, b)
        }
        _ => memory(a, private) && memory(b, private),
    }
}

fn span_overlap(a: &Operand, b: &Operand) -> bool {
    let span = |o: &Operand| match o {
        Operand::Tmp { index, ty } => (true, u32::from(*index), ty.bytes() as u32),
        Operand::Abs { address, ty } => (false, u32::from(*address), ty.bytes() as u32),
        _ => unreachable!("only places of known bytes"),
    };
    let ((ta, a0, an), (tb, b0, bn)) = (span(a), span(b));
    ta == tb && a0 < b0 + bn && b0 < a0 + an
}

/// An op between the def of `s` and the copy to `d`: it may name `s`
/// itself (in an op whose row takes any place there), but must not touch
/// `d` or its pointer; and when `d` is state, it must touch no state.
/// No op between may run other code.
fn in_range_ok(op: &Op, s: &Operand, d: &Operand, private: &Private) -> bool {
    let mut operands: Vec<Operand> = ops::reads(op).into_iter().cloned().collect();
    operands.extend(ops::writes(op));
    if let Op::Addr { of, .. } = op {
        operands.push(of.clone());
    }
    let any_place = matches!(
        op,
        Op::Copy { .. }
            | Op::Bin { .. }
            | Op::Cast { .. }
            | Op::Set { .. }
            | Op::Shift { .. }
            | Op::ShiftBy { .. }
            | Op::PropsAt { .. }
            | Op::TileAt { .. }
    );
    // An indexed load and a map read take bytes no operand names, so a
    // store to memory may not move past one (review rv134 F1).
    let hidden_read = matches!(
        op,
        Op::LoadAt { .. } | Op::PropsAt { .. } | Op::TileAt { .. }
    );
    if hidden_read && memory(d, private) {
        return false;
    }
    for o in &operands {
        if o == s {
            if !any_place {
                return false;
            }
            continue;
        }
        if touches(o, s, private) || touches(o, d, private) {
            return false;
        }
        if memory(d, private) && memory(o, private) {
            return false;
        }
    }
    match ops::effect(op) {
        Effect::None => true,
        Effect::State => !memory(d, private),
        Effect::Barrier => false,
    }
}

/// The def of `s` can store to `d` instead: its reads share no tracked
/// byte with `d` unless they are `d` itself.
fn def_ok(op: &Op, d: &Operand, private: &Private) -> bool {
    ops::reads(op)
        .into_iter()
        .all(|o| o == d || tracked(o, private).is_none() || !touches(o, d, private))
}
