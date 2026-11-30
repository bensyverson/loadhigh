//! Forwarding across blocks, once, after the rounds. Two defs are looked
//! for, each into a temporary or a private frame byte `d`:
//!
//! - a copy of another such place `s` (a returned record copied out of the
//!   callee's `ret`, an inlined routine's parameter);
//! - a bool set from a button (std.platformer's `pad()`).
//!
//! Where every read the def reaches can read `s`, or test the button,
//! instead, they all do and the def goes. All or none: a def that stays
//! gains nothing from reads moved off it. A read can, when:
//!
//! - every way to it passes the def, with no write after it to a byte of
//!   `d` or `s`, and no op that runs other code (ops::Effect::Barrier, and
//!   a replacing spawn's `Recycle`: a callee may write any frame);
//! - the way is made of `goto`s and tests. A walk's edge carries nothing,
//!   and a unit with a wait, or with a block entered from outside (a
//!   trail's `finally` or `when` blocks), is left alone;
//! - it reads `d` whole, as a value (not as a pointer or a stored text),
//!   in an op that writes no byte of `s`;
//! - for a button, it is a test of `d`'s truth.
//!
//! And no caller or callee reads `d` (live.rs ▸ call_exits, Calls). No
//! interrupt writes a temporary or a frame, and the buttons' latches
//! change only between ticks (runtime.asm ▸ Phase1).
//!
//! A source dearer to read than `d` (forward.rs ▸ rank: a frame byte for a
//! temporary) is a cycle a read more, and the copy it saves seven a byte,
//! so it is taken for at most [`DEARER_READS`] reads, none in a loop.

use ldh_ir::lir::{Block, EndAction, Idle, Op, Operand, Program, Term, Trail};

use crate::across_def::{Def, covers};
use crate::live::{self, Calls, Live};
use crate::ops::{self, Loc, Private, TEXT_BYTES, tracked};

/// The most reads a dearer source takes over.
const DEARER_READS: usize = 6;

/// The most blocks, and ops in them and the def's own, that one def's
/// value is followed through, so a unit's cost grows with its length and
/// not its square.
const BLOCKS: usize = 128;
const OPS: usize = 4096;

/// The most sweeps of a unit: a copy of a copy may free another.
const SWEEPS: usize = 3;

/// Every def forwarded that can be; whether anything changed.
pub(crate) fn run(p: &mut Program) -> bool {
    let private = Private::of(p);
    let calls = Calls::of(p, &private);
    let entered = entered_from_outside(p);
    let mut exits = vec![Live::new(); p.routines.len()];
    let none = Live::new();
    let mut changed = false;
    for (i, s) in p.scripts.iter_mut().enumerate() {
        if !entered.contains(&i) {
            changed |= unit(&mut s.blocks, s.entry, &none, &private, &calls);
        }
        live::call_exits(&s.blocks, &none, &private, &calls, &mut exits);
    }
    for r in crate::inline::callee_first(p).into_iter().rev() {
        let exit = std::mem::take(&mut exits[r]);
        let entry = p.routines[r].entry;
        changed |= unit(&mut p.routines[r].blocks, entry, &exit, &private, &calls);
        live::call_exits(&p.routines[r].blocks, &exit, &private, &calls, &mut exits);
    }
    changed
}

/// The scripts some trail enters at a block besides the entry.
fn entered_from_outside(p: &Program) -> Vec<usize> {
    let outside =
        |t: &&Trail| t.abort.is_some() || t.track.is_some() || matches!(t.idle, Idle::Block(_));
    (p.scenes.iter().flat_map(|s| &s.trails))
        .chain(p.kinds.iter().flat_map(|k| &k.trails))
        .filter(outside)
        .map(|t| t.script)
        .collect()
}

/// Whether control leaves each block only for another of the unit's by a
/// `goto`, a test or a walk's step, or leaves the unit for good.
fn never_waits(blocks: &[Block]) -> bool {
    blocks.iter().all(|b| {
        let ends = |e: &EndAction| matches!(e, EndAction::Ret | EndAction::Null);
        let term = match &b.term {
            Term::Goto(_)
            | Term::If { .. }
            | Term::Return
            | Term::ForPool { .. }
            | Term::ForNext { .. } => true,
            Term::End(e) => ends(e),
            Term::GotoScene { end, .. } => ends(end),
            _ => false,
        };
        term && !b.ops.iter().any(|op| {
            matches!(
                op,
                Op::Fork { .. } | Op::ForPark { .. } | Op::ForResume { .. }
            )
        })
    })
}

/// A block's successors, each with whether the edge carries a fact.
fn successors(t: &Term) -> Vec<(usize, bool)> {
    match t {
        Term::Goto(b) => vec![(*b, true)],
        Term::If {
            then, otherwise, ..
        } => vec![(*then, true), (*otherwise, true)],
        Term::ForPool { body, done, .. } | Term::ForNext { body, done, .. } => {
            vec![(*body, false), (*done, false)]
        }
        _ => Vec::new(),
    }
}

fn unit(blocks: &mut [Block], entry: usize, exit: &Live, private: &Private, calls: &Calls) -> bool {
    if !never_waits(blocks) {
        return false;
    }
    // The graph, which no rewrite changes.
    let mut preds: Vec<Vec<(usize, bool)>> = vec![Vec::new(); blocks.len()];
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
    for (b, block) in blocks.iter().enumerate() {
        for (s, carries) in successors(&block.term) {
            let Some(p) = preds.get_mut(s) else {
                return false;
            };
            p.push((b, carries));
            succs[b].push(s);
        }
    }
    let graph = Graph {
        entry,
        preds,
        succs,
        exit,
        private,
        calls,
    };
    let mut changed = false;
    for _ in 0..SWEEPS {
        let mut swept = false;
        for b in 0..blocks.len() {
            let mut i = 0;
            while i < blocks[b].ops.len() {
                match graph.plan(blocks, (b, i)) {
                    Some(plan) => {
                        plan.apply(blocks);
                        swept = true;
                    }
                    None => i += 1,
                }
            }
        }
        changed |= swept;
        if !swept {
            break;
        }
    }
    changed
}

/// What a def's destination holds somewhere: whether it surely holds the
/// source's value (`held`), and whether it may hold the def's (`reached`).
#[derive(Clone, Copy)]
struct State {
    held: bool,
    reached: bool,
}

/// The def's own point: its destination holds the source.
const AT_DEF: State = State {
    held: true,
    reached: true,
};

fn after(state: State, op: &Op, def: &Def) -> State {
    State {
        held: state.held && !def.spoiled_by(op),
        reached: state.reached && !ops::writes(op).iter().any(|w| covers(w, &def.dst)),
    }
}

/// A unit's graph and what is known of the program around it.
pub(crate) struct Graph<'a> {
    entry: usize,
    preds: Vec<Vec<(usize, bool)>>,
    succs: Vec<Vec<usize>>,
    /// The frame bytes read after this unit returns.
    exit: &'a Live,
    private: &'a Private,
    calls: &'a Calls,
}

/// The reads to rewrite, and the def to remove.
struct Plan {
    def: (usize, usize),
    ops: Vec<(usize, usize, Op)>,
    terms: Vec<(usize, Term)>,
}

impl Plan {
    fn apply(self, blocks: &mut [Block]) {
        for (b, i, op) in self.ops {
            blocks[b].ops[i] = op;
        }
        for (b, term) in self.terms {
            blocks[b].term = term;
        }
        blocks[self.def.0].ops.remove(self.def.1);
    }
}

impl Graph<'_> {
    /// Whether `op` reads a byte of `d`.
    pub(crate) fn reads(&self, op: &Op, d: &Operand) -> bool {
        let Some(locs) = tracked(d, self.private) else {
            return false;
        };
        let hits = |l: &[Loc]| l.iter().any(|x| locs.contains(x));
        if let Op::Call { routine, .. } = op {
            return self
                .calls
                .entry_of(*routine)
                .is_none_or(|e| locs.iter().any(|l| e.contains(l)));
        }
        ops::reads(op)
            .into_iter()
            .any(|o| tracked(o, self.private).is_some_and(|l| hits(&l)))
            || ops::pointers(op)
                .into_iter()
                .any(|p| hits(&ops::ptr_locs(p, self.private)))
            || ops::text_places(op).into_iter().any(|a| {
                locs.iter().any(
                    |l| matches!(l, Loc::Mem(m) if *m >= a && *m < a.saturating_add(TEXT_BYTES)),
                )
            })
    }

    pub(crate) fn term_reads(&self, term: &Term, d: &Operand) -> bool {
        let Some(locs) = tracked(d, self.private) else {
            return false;
        };
        let hits = |l: &[Loc]| l.iter().any(|x| locs.contains(x));
        ops::term_reads(term).into_iter().any(|o| {
            tracked(o, self.private).is_some_and(|l| hits(&l))
                || matches!(o, Operand::Ind { ptr, .. }
                    if hits(&ops::ptr_locs(*ptr, self.private)))
        })
    }

    /// What forwarding the def at `at` rewrites, when every read it reaches
    /// can be.
    fn plan(&self, blocks: &[Block], at: (usize, usize)) -> Option<Plan> {
        let def = Def::of(&blocks[at.0].ops[at.1], self.private)?;
        let (region, held) = self.region(blocks, at, &def)?;
        let mut plan = Plan {
            def: at,
            ops: Vec::new(),
            terms: Vec::new(),
        };
        // The def's block from the def on, then each block its value comes
        // into; the def's own, when it does, only up to the def.
        let rest = (at.0, at.1 + 1, blocks[at.0].ops.len(), AT_DEF);
        let others = region.iter().zip(&held).map(|(&b, &held)| {
            let end = if b == at.0 { at.1 } else { blocks[b].ops.len() };
            let state = State {
                held,
                reached: true,
            };
            (b, 0, end, state)
        });
        for (b, start, end, mut state) in std::iter::once(rest).chain(others) {
            let ops = blocks[b].ops.get(start..end).unwrap_or_default();
            for (i, op) in (start..).zip(ops) {
                if state.reached && self.reads(op, &def.dst) {
                    if !state.held {
                        return None;
                    }
                    plan.ops.push((b, i, def.instead(op, self)?));
                }
                state = after(state, op, &def);
            }
            // The def's block up to the def ends at the def, not at its
            // terminator.
            if start == 0 && b == at.0 {
                continue;
            }
            if !state.reached {
                continue;
            }
            let term = &blocks[b].term;
            if self.term_reads(term, &def.dst) {
                if !state.held {
                    return None;
                }
                plan.terms.push((b, def.instead_term(term, self)?));
            }
            let kept = tracked(&def.dst, self.private)?
                .iter()
                .any(|l| self.exit.contains(l));
            if matches!(term, Term::Return) && kept {
                return None;
            }
        }
        // A def nothing reads is the block pass's to drop.
        let reads = plan.ops.len() + plan.terms.len();
        let dear = def.dearer()
            && (reads > DEARER_READS
                || plan
                    .ops
                    .iter()
                    .map(|(b, ..)| *b)
                    .chain(plan.terms.iter().map(|(b, _)| *b))
                    .any(|b| self.in_a_loop(b)));
        (reads > 0 && !dear).then_some(plan)
    }

    /// What block `b` leaves, from `state` at its start, or, for the def's
    /// block, from the def.
    fn leaves(
        &self,
        blocks: &[Block],
        b: usize,
        state: State,
        at: (usize, usize),
        def: &Def,
    ) -> State {
        let (start, state) = if b == at.0 {
            (at.1 + 1, AT_DEF)
        } else {
            (0, state)
        };
        blocks[b].ops[start..]
            .iter()
            .fold(state, |s, op| after(s, op, def))
    }

    /// The blocks the def's value comes into, and whether each surely
    /// holds the source's value as it does. None past [`BLOCKS`] or
    /// [`OPS`].
    fn region(
        &self,
        blocks: &[Block],
        at: (usize, usize),
        def: &Def,
    ) -> Option<(Vec<usize>, Vec<bool>)> {
        let mut region: Vec<usize> = Vec::new();
        let mut ops = blocks[at.0].ops.len();
        if ops > OPS {
            return None;
        }
        // The def's block first, walked from the def; then each block its
        // value comes into. Coming round to the def's block again, the def
        // runs again, so nothing new is reached past it.
        let mut next = None;
        loop {
            let b = match next {
                None => at.0,
                Some(k) => match region.get(k) {
                    Some(&b) => b,
                    None => break,
                },
            };
            let first = next.is_none();
            next = Some(next.map_or(0, |k| k + 1));
            if (!first && b == at.0) || !self.leaves(blocks, b, AT_DEF, at, def).reached {
                continue;
            }
            for &s in &self.succs[b] {
                if !region.contains(&s) {
                    ops += blocks[s].ops.len();
                    if region.len() == BLOCKS || ops > OPS {
                        return None;
                    }
                    region.push(s);
                }
            }
        }
        // Held where every way in leaves it held: taken so, then lowered.
        let mut held = vec![true; region.len()];
        loop {
            let mut lowered = false;
            for k in 0..region.len() {
                let b = region[k];
                let all = b != self.entry
                    && self.preds[b].iter().all(|&(p, carries)| {
                        let came = if p == at.0 {
                            Some(AT_DEF)
                        } else {
                            region.iter().position(|&x| x == p).map(|j| State {
                                held: held[j],
                                reached: true,
                            })
                        };
                        carries && came.is_some_and(|s| self.leaves(blocks, p, s, at, def).held)
                    });
                if held[k] && !all {
                    held[k] = false;
                    lowered = true;
                }
            }
            if !lowered {
                return Some((region, held));
            }
        }
    }

    /// Whether `from` can run again: a way leads back to it, or the search
    /// ran past [`BLOCKS`].
    fn in_a_loop(&self, from: usize) -> bool {
        let mut seen: Vec<usize> = Vec::new();
        let mut work = self.succs[from].clone();
        while let Some(b) = work.pop() {
            if b == from || seen.len() == BLOCKS {
                return true;
            }
            if !seen.contains(&b) {
                seen.push(b);
                work.extend(&self.succs[b]);
            }
        }
        false
    }
}
