//! Whether `A` or the flags are read before they are overwritten, looking
//! ahead through a section's items: what the tracker's rewrites ask before
//! they drop the instruction that sets one.

use super::blocks::{Kind, kind};
use super::dataflow::{Analysis, Direction, order, solve};
use super::table::{FLOW_DIVERGENCES, Which};
use super::{Code, Edge, Effects, Flags, Flow, Insn, Item, R8, Use};

/// Whether `name` is an LIR block's label (lib.rs ▸ label): no row reads
/// `A` or a flag it has not set itself, so neither is live where a block
/// begins.
fn lir_block(name: &str) -> bool {
    name.strip_prefix('S')
        .and_then(|r| r.split_once("_B"))
        .is_some_and(|(s, b)| {
            !s.is_empty()
                && !b.is_empty()
                && s.bytes().all(|c| c.is_ascii_digit())
                && b.bytes().all(|c| c.is_ascii_digit())
        })
}

/// How `insn` meets `A` (`a`) or the flags. Where the table knows an
/// instruction does not read what the first, hand-written reading (flow.rs)
/// assumed it reads, that reading stands: it keeps the output of the
/// register tracker as it was (leaf dMGUoZ), and an instruction the table
/// lacks counts as a read.
fn use_of(insn: &Insn, a: bool) -> Use {
    let which = if a { Which::AUse } else { Which::FUse };
    if FLOW_DIVERGENCES
        .iter()
        .any(|d| d.which == which && (d.applies)(insn))
    {
        return Use::Reads;
    }
    match Effects::of(insn) {
        Some(e) if a => e.a_use(),
        Some(e) => e.f_use(),
        None => Use::Reads,
    }
}

/// Whether `A` and the flags are live, in that order.
type Live = (bool, bool);

const ALL_LIVE: Live = (true, true);

/// Liveness of `A` and the flags over a section's blocks: the backward
/// instance of the solver (dataflow.rs), at the table's exact uses. A
/// jump to a label of the section reads on at the label, round a loop to
/// the fixpoint; a call, a restart, a return, `jp hl`, a jump out of the
/// section, the section's end and anything not understood read both; an
/// LIR block's label reads neither.
pub struct Liveness<'a> {
    code: &'a Code,
    /// Each block's live-out.
    out: Vec<Live>,
}

/// How `insn` meets `A` (`a`) or the flags by the table, where a jump
/// whose every way on is a block of this section (`inside`) reads only
/// its condition; any other branch reads both.
fn exact_use(insn: &Insn, a: bool, inside: bool) -> Use {
    let Some(e) = Effects::of(insn) else {
        return Use::Reads;
    };
    if e.flow.branches() && !(inside && matches!(e.flow, Flow::Jump | Flow::CondJump)) {
        return Use::Reads;
    }
    if a {
        if e.reads.contains(R8::A) {
            Use::Reads
        } else if e.writes.contains(R8::A) {
            Use::Kills
        } else {
            Use::Passes
        }
    } else if !e.flags_read.is_empty() {
        Use::Reads
    } else if e.flags_written() == Flags::ALL {
        Use::Kills
    } else {
        Use::Passes
    }
}

fn step(live: bool, u: Use) -> bool {
    match u {
        Use::Reads => true,
        Use::Kills => false,
        Use::Passes => live,
    }
}

struct Backward<'c> {
    code: &'c Code,
    preds: Vec<Vec<usize>>,
}

/// Whether block `b` may leave the section or run off its end; when not,
/// every way on from its last instruction is a block of the section.
pub(super) fn leaves(code: &Code, b: usize) -> bool {
    let edges = &code.blocks[b].edges;
    edges.is_empty() || edges.contains(&Edge::Out)
}

impl Backward<'_> {
    /// The live-in of block `b` from its live-out.
    fn live_in(&self, b: usize, out: Live) -> Live {
        let block = &self.code.blocks[b];
        if block.label.as_deref().is_some_and(lir_block) {
            return (false, false);
        }
        let inside = !leaves(self.code, b);
        let (mut a, mut f) = out;
        for item in self.code.items[block.start..block.end].iter().rev() {
            match kind(item) {
                Kind::Quiet | Kind::Label(_) => {}
                Kind::Other => (a, f) = ALL_LIVE,
                Kind::Insn(insn) => {
                    a = step(a, exact_use(insn, true, inside));
                    f = step(f, exact_use(insn, false, inside));
                }
            }
        }
        (a, f)
    }
}

impl Analysis for Backward<'_> {
    type Fact = Live;

    fn join(&self, node: usize, from: &[Live]) -> Option<Live> {
        let boundary = if leaves(self.code, node) {
            ALL_LIVE
        } else {
            (false, false)
        };
        Some(
            from.iter()
                .fold(boundary, |(a, f), (x, y)| (a || *x, f || *y)),
        )
    }

    fn transfer(&self, node: usize, out: &Live, send: &mut dyn FnMut(usize, Live)) {
        let live_in = self.live_in(node, *out);
        for &p in &self.preds[node] {
            send(p, live_in);
        }
    }
}

impl<'a> Liveness<'a> {
    /// Solves liveness over `code`'s blocks.
    pub fn of(code: &'a Code) -> Liveness<'a> {
        let n = code.blocks.len();
        let mut succs = vec![Vec::new(); n];
        let mut preds = vec![Vec::new(); n];
        for (b, block) in code.blocks.iter().enumerate() {
            for e in &block.edges {
                if let Edge::Fall(s) | Edge::Jump(s) | Edge::Cond(s) = *e {
                    succs[b].push(s);
                    preds[s].push(b);
                }
            }
        }
        // Liveness flows from the exits: every block is a root.
        let roots: Vec<usize> = (0..n).collect();
        let order = order(&succs, &roots, Direction::Backward);
        let problem = Backward { code, preds };
        // Liveness only grows, so it settles; were it not to, all live.
        let out = match solve(&problem, &order) {
            Ok(sol) => sol
                .input
                .into_iter()
                .map(|i| i.unwrap_or(ALL_LIVE))
                .collect(),
            Err(_) => vec![ALL_LIVE; n],
        };
        Liveness { code, out }
    }

    /// Whether `A` (`a`) or the flags are live before item `i`: read
    /// before they are overwritten on some way on.
    pub fn live(&self, i: usize, a: bool) -> bool {
        let blocks = &self.code.blocks;
        let Some(b) = blocks.partition_point(|b| b.start <= i).checked_sub(1) else {
            return true;
        };
        let block = &blocks[b];
        if i >= block.end {
            return true;
        }
        if i == block.start && block.label.as_deref().is_some_and(lir_block) {
            return false;
        }
        let inside = !leaves(self.code, b);
        let mut live = if a { self.out[b].0 } else { self.out[b].1 };
        for item in self.code.items[i..block.end].iter().rev() {
            live = match kind(item) {
                Kind::Quiet | Kind::Label(_) => live,
                Kind::Other => true,
                Kind::Insn(insn) => step(live, exact_use(insn, a, inside)),
            };
        }
        live
    }
}

/// How `items` from the start meet `A` (`a`) or the flags: the first
/// instruction that reads or kills it decides. Where a block begins,
/// neither is live; any other label, a branch other than a jump to a
/// block, the end of the code or anything not understood counts as a
/// read.
pub fn live(items: &[Item], a: bool) -> bool {
    for item in items {
        match kind(item) {
            Kind::Quiet => {}
            Kind::Label(name) => return !lir_block(name),
            Kind::Other => return true,
            Kind::Insn(insn) => {
                if let Some(to) = insn.jump_target()
                    && lir_block(&to.0)
                {
                    if insn.y.is_none() {
                        return false;
                    }
                    if !a {
                        return true;
                    }
                    continue;
                }
                match use_of(insn, a) {
                    Use::Reads => return true,
                    Use::Kills => return false,
                    Use::Passes => {}
                }
            }
        }
    }
    true
}
