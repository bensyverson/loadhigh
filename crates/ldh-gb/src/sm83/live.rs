//! Whether `A`, the flags or one of `B` to `E` is read before it is
//! overwritten, looking ahead through a section's items: what the
//! tracker's rewrites ask before they drop the instruction that sets one,
//! and what step 4.6b's plant and sweep ask of `B` and `C` (track/bytes.rs).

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

/// What is live at a point, a bit each: `A`, the flags, `B` to `E`, and
/// for `B` and `C` also whether an instruction of the section reads them
/// before anything writes them, a call, a return or a jump out coming
/// first (`B_READ`, `C_READ`: what passes an LIR block's label).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Live(u8);

const LA: u8 = 1;
const LF: u8 = 2;
const LB: u8 = 4;
const LC: u8 = 8;
const LD: u8 = 16;
const LE: u8 = 32;
const B_READ: u8 = 64;
const C_READ: u8 = 128;

/// Everything a way out of the section may read.
const ALL_LIVE: Live = Live(LA | LF | LB | LC | LD | LE);

impl Live {
    fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    fn set(&mut self, bit: u8, on: bool) {
        if on {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }

    fn union(self, o: Live) -> Live {
        Live(self.0 | o.0)
    }

    /// Where an LIR block's label begins: neither `A` nor a flag, and of
    /// `B` and `C` only what an instruction after it reads first
    /// (patterns.md §1: BC dies at every op boundary, so a call, a return
    /// or a jump out past it reads nothing its ways in left).
    fn at_lir_label(self) -> Live {
        let mut l = self;
        l.set(LA, false);
        l.set(LF, false);
        l.set(LB, self.has(B_READ));
        l.set(LC, self.has(C_READ));
        l
    }

    /// Before `insn`, from after it; `inside` as [`exact_use`]'s.
    fn before(self, insn: &Insn, inside: bool) -> Live {
        let mut l = self;
        l.set(LA, step(self.has(LA), exact_use(insn, true, inside)));
        l.set(LF, step(self.has(LF), exact_use(insn, false, inside)));
        for (r, bit) in [(R8::B, LB), (R8::C, LC), (R8::D, LD), (R8::E, LE)] {
            l.set(bit, step(self.has(bit), reg_use(insn, r, inside)));
        }
        for (r, bit) in [(R8::B, B_READ), (R8::C, C_READ)] {
            l.set(bit, read_first(self.has(bit), insn, r, inside));
        }
        l
    }

    /// A line that is not understood: everything may be read.
    fn other() -> Live {
        Live(ALL_LIVE.0 | B_READ | C_READ)
    }
}

/// Liveness of `A`, the flags and `B` to `E` over a section's blocks: the
/// backward instance of the solver (dataflow.rs), at the table's exact
/// uses. A jump to a label of the section reads on at the label, round a
/// loop to the fixpoint; a call, a restart, a return, `jp hl`, a jump out
/// of the section, the section's end and anything not understood read
/// all; an LIR block's label reads neither `A` nor the flags, and of `B`
/// and `C` only what an instruction after it reads before writing them,
/// before any call, return or jump out ([`Live::at_lir_label`]); `D` and
/// `E` pass it.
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

/// How `insn` meets register `r`, as [`exact_use`] meets `A`.
fn reg_use(insn: &Insn, r: R8, inside: bool) -> Use {
    let Some(e) = Effects::of(insn) else {
        return Use::Reads;
    };
    let leaves = e.flow.branches() && !(inside && matches!(e.flow, Flow::Jump | Flow::CondJump));
    if leaves || e.reads.contains(r) {
        Use::Reads
    } else if e.writes.contains(r) {
        Use::Kills
    } else {
        Use::Passes
    }
}

/// Whether an instruction reads `r` before anything writes it, from
/// before `insn`, `after` being that from after it: a call, a restart, an
/// unconditional return, `jp hl` and a jump out end the search, since
/// what they read of `B` and `C` the op that reaches them wrote.
fn read_first(after: bool, insn: &Insn, r: R8, inside: bool) -> bool {
    let Some(e) = Effects::of(insn) else {
        return true;
    };
    match e.flow {
        Flow::Call | Flow::Reset | Flow::Return | Flow::JumpHl => false,
        Flow::Jump if !inside => false,
        Flow::CondCall | Flow::CondReturn => after,
        Flow::CondJump if !inside => after,
        _ if e.reads.contains(r) => true,
        _ if e.writes.contains(r) => false,
        _ => after,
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

/// Before items `from..to` of `code`, from after them; `inside` as
/// [`exact_use`]'s.
fn back_through(code: &Code, from: usize, to: usize, out: Live, inside: bool) -> Live {
    let mut l = out;
    for item in code.items[from..to].iter().rev() {
        match kind(item) {
            Kind::Quiet | Kind::Label(_) => {}
            Kind::Other => l = Live::other(),
            Kind::Insn(insn) => l = l.before(insn, inside),
        }
    }
    l
}

impl Backward<'_> {
    /// The live-in of block `b` from its live-out.
    fn live_in(&self, b: usize, out: Live) -> Live {
        let block = &self.code.blocks[b];
        let inside = !leaves(self.code, b);
        let l = back_through(self.code, block.start, block.end, out, inside);
        if block.label.as_deref().is_some_and(lir_block) {
            l.at_lir_label()
        } else {
            l
        }
    }
}

impl Analysis for Backward<'_> {
    type Fact = Live;

    fn join(&self, node: usize, from: &[Live]) -> Option<Live> {
        let edges = &self.code.blocks[node].edges;
        // Off the section's end anything may read; where it leaves by a
        // return or a jump, that instruction says what is read.
        let boundary = if edges.is_empty() {
            Live::other()
        } else if edges.contains(&Edge::Out) {
            ALL_LIVE
        } else {
            Live::default()
        };
        Some(from.iter().fold(boundary, |a, x| a.union(*x)))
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
                .map(|i| i.unwrap_or(Live::other()))
                .collect(),
            Err(_) => vec![Live::other(); n],
        };
        Liveness { code, out }
    }

    /// What is live before item `i`; None past the blocks.
    fn at(&self, i: usize) -> Option<Live> {
        let blocks = &self.code.blocks;
        let b = blocks.partition_point(|b| b.start <= i).checked_sub(1)?;
        let block = &blocks[b];
        if i >= block.end {
            return None;
        }
        let inside = !leaves(self.code, b);
        let l = back_through(self.code, i, block.end, self.out[b], inside);
        if i == block.start && block.label.as_deref().is_some_and(lir_block) {
            Some(l.at_lir_label())
        } else {
            Some(l)
        }
    }

    /// Whether `A` (`a`) or the flags are live before item `i`: read
    /// before they are overwritten on some way on.
    pub fn live(&self, i: usize, a: bool) -> bool {
        self.at(i).is_none_or(|l| l.has(if a { LA } else { LF }))
    }

    /// Whether register `r` (`A` to `E`; `H` and `L` always count as
    /// live) is live before item `i`.
    pub fn live_reg(&self, i: usize, r: R8) -> bool {
        let bit = match r {
            R8::A => LA,
            R8::B => LB,
            R8::C => LC,
            R8::D => LD,
            R8::E => LE,
            R8::H | R8::L => return true,
        };
        self.at(i).is_none_or(|l| l.has(bit))
    }

    /// The LIR block labels from which an instruction reads `B` or `C`
    /// before anything writes it, a call, a return or a jump out coming
    /// first: where the section breaks patterns.md §1's contract that this
    /// liveness assumes.
    pub fn label_reads(&self) -> Vec<(String, R8)> {
        let mut out = Vec::new();
        for (b, block) in self.code.blocks.iter().enumerate() {
            let Some(name) = block.label.as_deref().filter(|n| lir_block(n)) else {
                continue;
            };
            let inside = !leaves(self.code, b);
            let l = back_through(self.code, block.start, block.end, self.out[b], inside);
            for (r, bit) in [(R8::B, B_READ), (R8::C, C_READ)] {
                if l.has(bit) {
                    out.push((name.to_owned(), r));
                }
            }
        }
        out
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
