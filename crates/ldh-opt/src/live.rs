//! Liveness of the bytes the passes track (temporaries and private
//! frames, ops.rs) over one script's or routine's blocks, and what it
//! allows: an op whose only effect is a store no later read needs is
//! removed; a value computed into a dead place only to be copied on is
//! computed into the copy's destination; and a call or `emit` keeps only
//! the temporaries live across it.
//!
//! At the end of a script's turn nothing tracked is live (no temporary
//! lives across a wait, and a routine's frame never outlives its call);
//! at a routine's `return`, its own frame is (its caller reads `ret`). A
//! call reads its callee's frame, and nothing else tracked: a routine
//! stores into each frame it calls before the call reads it.

use std::collections::BTreeSet;

use ldh_ir::lir::{Block, FrameSpan, Op, Operand, Term};

use crate::ops::{self, Effect, Loc, Private, memory, tracked};

type Live = BTreeSet<Loc>;

/// One cleaning of `blocks`; whether anything changed.
pub(crate) fn clean(blocks: &mut [Block], own: Option<FrameSpan>, private: &Private) -> bool {
    let exit = own_bytes(own, private);
    let live_in = live_ins(blocks, &exit, private);
    let mut changed = false;
    for b in blocks.iter_mut() {
        let out = live_out(&b.term, &live_in, &exit);
        changed |= sweep(b, out.clone(), private);
        let after = afters(b, out, private);
        changed |= coalesce(b, &after, private);
    }
    changed
}

fn own_bytes(own: Option<FrameSpan>, private: &Private) -> Live {
    own.map(|f| frame_locs(f, private)).unwrap_or_default()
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
fn step(op: &Op, live: &mut Live, private: &Private) {
    match op {
        Op::Call { routine, .. } => {
            if let Some(f) = private.frame(*routine) {
                live.extend(frame_locs(f, private));
            }
            return;
        }
        Op::Emit { .. } | Op::LeaveFor | Op::Fork { .. } | Op::Abort { .. } => return,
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
}

fn live_ins(blocks: &[Block], exit: &Live, private: &Private) -> Vec<Live> {
    let mut live_in = vec![Live::new(); blocks.len()];
    loop {
        let mut changed = false;
        for b in (0..blocks.len()).rev() {
            let mut live = live_out(&blocks[b].term, &live_in, exit);
            term_uses(&blocks[b].term, private, &mut live);
            for op in blocks[b].ops.iter().rev() {
                step(op, &mut live, private);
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
fn afters(b: &Block, mut out: Live, private: &Private) -> Vec<Live> {
    term_uses(&b.term, private, &mut out);
    let mut v = vec![Live::new(); b.ops.len()];
    for (i, op) in b.ops.iter().enumerate().rev() {
        v[i] = out.clone();
        step(op, &mut out, private);
    }
    v
}

/// The dead stores of `b` removed, and each call's kept temporaries cut
/// to the live ones; whether anything changed.
fn sweep(b: &mut Block, out: Live, private: &Private) -> bool {
    let after = afters(b, out, private);
    let mut changed = false;
    let mut keep = Vec::with_capacity(b.ops.len());
    for (op, live) in b.ops.drain(..).zip(after) {
        if ops::effect(&op) == Effect::None && dead(&op, &live, private) {
            changed = true;
            continue;
        }
        let mut op = op;
        if let Op::Call { live_temps, .. } | Op::Emit { live_temps, .. } = &mut op {
            let need = live
                .iter()
                .filter_map(|l| match l {
                    Loc::Tmp(i) => Some(i + 1),
                    Loc::Mem(_) => None,
                })
                .max()
                .unwrap_or(0);
            if need < *live_temps {
                *live_temps = need;
                changed = true;
            }
        }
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
        for k in j..i {
            ops::all_mut(&mut b.ops[k], &mut |o| {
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
