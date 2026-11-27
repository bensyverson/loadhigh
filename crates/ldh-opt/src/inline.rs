//! 06's pass 1, inlining small `fn`s and `proc`s: a routine of at most
//! [`INLINE_OPS`] ops, with no `for` over a pool, is expanded at each call,
//! removing the call, its `ret` and the saving of the caller's temporaries
//! around it. Routines are inlined callee first, so a routine is measured
//! with its own small callees already in it; one no call is left to is
//! dropped.
//!
//! The expansion keeps the callee's static frame: the caller still stores
//! the arguments there and the body still reads them, so the program does
//! what the call did, in the same order; the `forward` pass is what then
//! carries the arguments to their reads. The callee's temporaries move up
//! past the caller's that the call kept (its `live_temps`), which the
//! callee's code would have clobbered and the call restored, and a call
//! whose callee would then need more than LIR's [`TEMP_BYTES`] is left as
//! it is.
//!
//! A one-block callee's ops go in place of the call. A longer one's
//! blocks are appended to the caller's, the call's block split at it: the
//! block before jumps to the callee's entry, the callee's `return`s go to
//! a new block that holds the rest, so no existing block changes its index
//! (a resume label, an idle block, a dispatch's `wait until` blocks).

use ldh_ir::lir::{Block, BlockId, Op, Operand, Program, Routine, TEMP_BYTES, Term};

use crate::ops;

/// The most ops a routine may have and be inlined: the box helpers, `cell_of`
/// and `solid_at` of std.platformer, not `move_x`.
pub const INLINE_OPS: usize = 16;

pub(crate) fn run(p: &mut Program) {
    let n = p.routines.len();
    let mut inlinable = vec![false; n];
    for r in callee_first(p) {
        let mut blocks = std::mem::take(&mut p.routines[r].blocks);
        expand(&mut blocks, &p.routines, &inlinable);
        p.routines[r].blocks = blocks;
        inlinable[r] = small(p, r);
    }
    for s in 0..p.scripts.len() {
        let mut blocks = std::mem::take(&mut p.scripts[s].blocks);
        expand(&mut blocks, &p.routines, &inlinable);
        p.scripts[s].blocks = blocks;
    }
}

/// The routines in an order where each comes after every routine it calls
/// (the call graph is acyclic, 04 §5).
pub(crate) fn callee_first(p: &Program) -> Vec<usize> {
    let n = p.routines.len();
    let mut done = vec![false; n];
    let mut order = Vec::with_capacity(n);
    fn visit(p: &Program, r: usize, done: &mut [bool], order: &mut Vec<usize>) {
        if done[r] {
            return;
        }
        done[r] = true;
        for c in calls(&p.routines[r].blocks) {
            if c < done.len() {
                visit(p, c, done, order);
            }
        }
        order.push(r);
    }
    for r in 0..n {
        visit(p, r, &mut done, &mut order);
    }
    order
}

fn calls(blocks: &[Block]) -> impl Iterator<Item = usize> + '_ {
    blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Call { routine, .. } => Some(*routine),
            _ => None,
        })
}

/// Whether routine `r` may be inlined: small, no `for` over a pool, every
/// block leaving by `goto`, `if` or `return`, and not one the hardware
/// layer calls (the effect player, the scene-start stops).
fn small(p: &Program, r: usize) -> bool {
    let routine = &p.routines[r];
    let ops: usize = routine.blocks.iter().map(|b| b.ops.len()).sum();
    ops <= INLINE_OPS
        && !(p.sound.iter())
            .flat_map(|s| s.called_by_hardware())
            .any(|h| h == r)
        && routine.blocks.iter().all(|b| {
            matches!(b.term, Term::Goto(_) | Term::If { .. } | Term::Return)
                && !b.ops.iter().any(Op::walks)
        })
}

/// The bytes of temporaries `blocks` use, counting those its calls keep.
fn temp_bytes(blocks: &[Block]) -> u8 {
    let mut hw = 0u8;
    for b in blocks {
        for op in &b.ops {
            match op {
                Op::Call { live_temps, .. }
                | Op::Emit { live_temps, .. }
                | Op::Spawn {
                    live_temps: Some(live_temps),
                    ..
                } => hw = hw.max(*live_temps),
                _ => {}
            }
            let mut op = op.clone();
            ops::all_mut(&mut op, &mut |o| {
                if let Operand::Tmp { index, ty } = o {
                    hw = hw.max(index.saturating_add(ty.bytes() as u8));
                }
            });
        }
        let mut t = b.term.clone();
        ops::term_all_mut(&mut t, &mut |o| {
            if let Operand::Tmp { index, ty } = o {
                hw = hw.max(index.saturating_add(ty.bytes() as u8));
            }
        });
    }
    hw
}

/// Every call in `blocks` of an inlinable routine that fits, expanded.
fn expand(blocks: &mut Vec<Block>, routines: &[Routine], inlinable: &[bool]) {
    let mut b = 0;
    while b < blocks.len() {
        let mut i = 0;
        while i < blocks[b].ops.len() {
            let Op::Call {
                routine,
                live_temps,
            } = blocks[b].ops[i]
            else {
                i += 1;
                continue;
            };
            let callee = &routines[routine];
            if !inlinable.get(routine).copied().unwrap_or(false)
                || live_temps + temp_bytes(&callee.blocks) > TEMP_BYTES
            {
                i += 1;
                continue;
            }
            let body: Vec<Block> = callee
                .blocks
                .iter()
                .map(|cb| shifted(cb, live_temps))
                .collect();
            if body.len() == 1 && body[0].term == Term::Return {
                let n = body[0].ops.len();
                blocks[b].ops.splice(i..=i, body[0].ops.iter().cloned());
                i += n;
                continue;
            }
            split(blocks, b, i, body, callee.entry);
            // The rest of the block is now the last one appended.
            break;
        }
        b += 1;
    }
}

/// Block `b` split at its op `i`, a call, with the callee's `body` (its
/// entry `entry`) appended between the two halves.
fn split(blocks: &mut Vec<Block>, b: usize, i: usize, body: Vec<Block>, entry: BlockId) {
    let base = blocks.len();
    let rest_id = base + body.len();
    let trail = blocks[b].trail;
    let rest = Block {
        file: blocks[b].file.clone(),
        line: blocks[b].line,
        ops: blocks[b].ops.split_off(i + 1),
        term: std::mem::replace(&mut blocks[b].term, Term::Goto(base + entry)),
        trail,
    };
    blocks[b].ops.pop();
    for mut cb in body {
        cb.term = match cb.term {
            Term::Return => Term::Goto(rest_id),
            Term::Goto(t) => Term::Goto(base + t),
            Term::If {
                cond,
                then,
                otherwise,
            } => Term::If {
                cond,
                then: base + then,
                otherwise: base + otherwise,
            },
            other => other,
        };
        cb.trail = trail;
        blocks.push(cb);
    }
    blocks.push(rest);
}

/// A callee's block with its temporaries moved up `by` bytes, and its
/// calls and emits keeping the caller's too.
fn shifted(b: &Block, by: u8) -> Block {
    let mut b = b.clone();
    if by == 0 {
        return b;
    }
    let mut up = |o: &mut Operand| {
        if let Operand::Tmp { index, .. } = o {
            *index += by;
        }
    };
    for op in &mut b.ops {
        ops::all_mut(op, &mut up);
        if let Op::Call { live_temps, .. }
        | Op::Emit { live_temps, .. }
        | Op::Spawn {
            live_temps: Some(live_temps),
            ..
        } = op
        {
            *live_temps += by;
        }
    }
    ops::term_all_mut(&mut b.term, &mut up);
    b
}

/// The routines the hardware layer calls: power-on, the field defaults,
/// the raster fills and the sound driver's.
pub(crate) fn hardware_routines(p: &Program) -> Vec<usize> {
    (p.sound.iter())
        .flat_map(|s| s.called_by_hardware())
        .chain(p.power_on)
        .chain(p.field_defaults.iter().map(|d| d.routine))
        .chain(
            p.raster
                .iter()
                .flat_map(|r| r.fills.iter().flatten().copied()),
        )
        .collect()
}

/// The routines no code calls any more dropped, every call and the
/// routines the hardware layer calls renumbered: after every pass, since the later ones read an
/// inlined routine's frame through its routine (ops::Private).
pub(crate) fn drop_uncalled(p: &mut Program) {
    let n = p.routines.len();
    let hardware = hardware_routines(p);
    let mut live = vec![false; n];
    let mut work: Vec<usize> = p
        .scripts
        .iter()
        .flat_map(|s| calls(&s.blocks).collect::<Vec<_>>())
        .chain(hardware)
        .collect();
    while let Some(r) = work.pop() {
        if r < n && !live[r] {
            live[r] = true;
            work.extend(calls(&p.routines[r].blocks));
        }
    }
    let mut new_index = vec![usize::MAX; n];
    let mut next = 0;
    for (r, &keep) in live.iter().enumerate() {
        if keep {
            new_index[r] = next;
            next += 1;
        }
    }
    let renumber = |blocks: &mut [Block]| {
        for b in blocks {
            for op in &mut b.ops {
                if let Op::Call { routine, .. } = op {
                    *routine = new_index[*routine];
                }
            }
        }
    };
    for s in &mut p.scripts {
        renumber(&mut s.blocks);
    }
    let old = std::mem::take(&mut p.routines);
    for (r, mut routine) in old.into_iter().enumerate() {
        if live[r] {
            renumber(&mut routine.blocks);
            p.routines.push(routine);
        }
    }
    p.power_on = p.power_on.map(|r| new_index[r]);
    for d in &mut p.field_defaults {
        d.routine = new_index[d.routine];
    }
    if let Some(r) = p.raster.as_mut() {
        for f in r.fills.iter_mut().flatten() {
            *f = new_index[*f];
        }
    }
    if let Some(s) = p.sound.as_mut() {
        s.effects = s.effects.map(|r| new_index[r]);
        s.voices = s.voices.map(|r| new_index[r]);
    }
}
