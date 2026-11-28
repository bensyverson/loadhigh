//! Liveness of the expression temporaries, and the stores to them no way
//! on reads (project/2026-11-27-typed-backend-design.md ▸ Step 4.3; leaf
//! Ed4VPL).
//!
//! The temporaries are twelve bytes of HRAM: hT0's eight, then hWide's
//! four, in one section of runtime.asm, so `hWide + n` is `hT0 + 8 + n`.
//! Each byte is its own place. Only an `ld`/`ldh` of `A` named by a
//! temporary's symbol (`hT0`, `hT0 + n`, `hWide`, `hWide + n`) is a load
//! or store of one byte; everything that may reach one some other way
//! reads all twelve: an access through `HL`, `BC`, `DE` or `[c]`, an
//! address in the high page as a number, a symbol with an offset (it may
//! step past its own storage), any other spelling naming a temporary, a
//! call, a restart, a return, `jp hl`, a jump out of the section, the
//! section's end, data, and any line the table does not know. A bare
//! symbol other than the two is a label of its own, never a temporary
//! (runtime.asm defines no alias for one).
//!
//! Under [`Exits::Die`] (`Switches::temps_die_at_exits`), the lowering's
//! promise that no temporary is live at a compiled routine's return or
//! across a jump from one of its sections into another (06 ▸ LIR,
//! Revision 1938; decision fPnNpj) makes `ret`, `ret cc` and a jump to a
//! label of another scripts' or routines' section read none. `reti`,
//! `jp hl` and a jump anywhere else still read all.

use std::collections::{HashMap, HashSet};

use super::blocks::{Kind, kind};
use super::dataflow::{Analysis, Direction, order, solve};
use super::live::leaves;
use super::{Code, Edge, Effects, Expr, Flow, Insn, Item, MemClass, Mnemonic, Operand, R8};

/// A set of the twelve temporary bytes, bit `n` for `hT0 + n`.
type Temps = u16;

/// Every temporary byte.
pub const ALL_TEMPS: Temps = (1 << 12) - 1;

/// The byte of the temporaries `e` names, `hT0 + n` as `n`: only the
/// spellings the emitter writes.
pub fn temp_byte(e: &Expr) -> Option<u8> {
    let (base, rest) = match e.0.strip_prefix("hT0") {
        Some(r) => (0, r),
        None => (8, e.0.strip_prefix("hWide")?),
    };
    let n: u8 = match rest {
        "" => 0,
        _ => {
            let d = rest.strip_prefix(" + ")?;
            if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) || d.len() > 2 {
                return None;
            }
            d.parse().ok()?
        }
    };
    let n = base + n;
    (n < 12).then_some(n)
}

/// Whether the address `e` names, by an `ldh` (`high`) or an `ld`, may be
/// a temporary's: anything but a number outside the high page, or a bare
/// symbol other than hT0 and hWide.
fn may_be_temp(e: &Expr, high: bool) -> bool {
    if let Some(v) = e.literal() {
        let at = if high && v <= 0xFF { 0xFF00 + v } else { v };
        return (0xFF80..0xFFFF).contains(&at);
    }
    let s = e.0.as_str();
    let bare = s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && s.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_');
    !bare || s.starts_with("hT0") || s.starts_with("hWide")
}

/// What the temporaries are where a section's code leaves it by a
/// return or a jump to another section's label.
#[derive(Clone, Copy, Debug)]
pub enum Exits<'a> {
    /// Every way out reads every temporary.
    ReadAll,
    /// A return (`ret`, `ret cc`), and a jump to one of these labels (the
    /// scripts' and routines' sections' others), read none: the lowering
    /// keeps no temporary live there (06 ▸ LIR, Revision 1938).
    Die(&'a HashSet<String>),
}

impl Exits<'_> {
    /// Whether `insn`, a way out of its section, reads no temporary.
    fn dies_at(self, insn: &Insn, flow: Flow) -> bool {
        let Exits::Die(labels) = self else {
            return false;
        };
        match flow {
            Flow::Return | Flow::CondReturn => insn.op == Mnemonic::Ret,
            Flow::Jump | Flow::CondJump => insn
                .jump_target()
                .is_some_and(|t| labels.contains(t.0.as_str())),
            _ => false,
        }
    }
}

/// How an instruction meets the temporaries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TempUse {
    /// Loads byte `n`.
    Load(u8),
    /// Stores `A` to byte `n`, the whole byte, reading none.
    Store(u8),
    /// May read any of them.
    All,
    /// Touches none.
    None,
}

/// The temporary byte `insn` stores `A` to, when it is such a store.
pub fn temp_store(insn: &Insn) -> Option<u8> {
    match (insn.op, &insn.x, &insn.y) {
        (Mnemonic::Ld | Mnemonic::Ldh, Some(Operand::Mem(e)), Some(Operand::R8(R8::A))) => {
            temp_byte(e)
        }
        _ => None,
    }
}

/// How `insn` meets the temporaries, where a jump whose every way on is a
/// block of this section (`inside`) reads none, and so does a way out
/// `exits` says the temporaries die at; any other branch reads all. A
/// stack access reads all where the section moves `SP` (`sp_moved`).
fn temp_use(insn: &Insn, inside: bool, sp_moved: bool, exits: Exits<'_>) -> TempUse {
    let Some(e) = Effects::of(insn) else {
        return TempUse::All;
    };
    if e.flow.branches()
        && !(inside && matches!(e.flow, Flow::Jump | Flow::CondJump))
        && !exits.dies_at(insn, e.flow)
    {
        return TempUse::All;
    }
    if let Some(n) = temp_store(insn) {
        return TempUse::Store(n);
    }
    if let (Mnemonic::Ld | Mnemonic::Ldh, Some(Operand::R8(R8::A)), Some(Operand::Mem(m))) =
        (insn.op, &insn.x, &insn.y)
        && let Some(n) = temp_byte(m)
    {
        return TempUse::Load(n);
    }
    let reaches = |c: Option<MemClass>| match c {
        None => false,
        // The stack is where `SP` points, which a move may have made a
        // temporary (`ld sp, hl` at hT0, then `pop`).
        Some(MemClass::Stack) => sp_moved,
        Some(MemClass::Hl | MemClass::Bc | MemClass::De | MemClass::IoC) => true,
        Some(c @ (MemClass::Abs | MemClass::High)) => [&insn.x, &insn.y]
            .iter()
            .any(|o| matches!(o, Some(Operand::Mem(m)) if may_be_temp(m, c == MemClass::High))),
    };
    if reaches(e.mem_read) || reaches(e.mem_write) {
        TempUse::All
    } else {
        TempUse::None
    }
}

fn step(live: Temps, u: TempUse) -> Temps {
    match u {
        TempUse::Load(n) => live | 1 << n,
        TempUse::Store(n) => live & !(1 << n),
        TempUse::All => ALL_TEMPS,
        TempUse::None => live,
    }
}

/// Liveness of the temporaries over a section's blocks: the backward
/// instance of the solver. A jump to a label of the section reads on at
/// the label, round loops to the fixpoint; every way out reads all.
pub struct TempLiveness<'a> {
    code: &'a Code,
    sp_moved: bool,
    exits: Exits<'a>,
    /// Each block's live-out.
    out: Vec<Temps>,
}

struct Backward<'c> {
    code: &'c Code,
    sp_moved: bool,
    exits: Exits<'c>,
    preds: Vec<Vec<usize>>,
}

/// What block `b`'s way out of the section reads: none where it has none,
/// or where its last instruction is a way out `exits` says the
/// temporaries die at (a branch ends its block); else all.
fn boundary(code: &Code, b: usize, exits: Exits<'_>) -> Temps {
    if !leaves(code, b) {
        return 0;
    }
    let block = &code.blocks[b];
    let dies = !block.edges.is_empty()
        && code.items[block.start..block.end]
            .iter()
            .rev()
            .find_map(|item| match kind(item) {
                Kind::Insn(insn) => Some(insn),
                _ => None,
            })
            .and_then(|insn| Some((insn, Effects::of(insn)?)))
            .is_some_and(|(insn, e)| exits.dies_at(insn, e.flow));
    if dies { 0 } else { ALL_TEMPS }
}

impl Backward<'_> {
    fn live_in(&self, b: usize, out: Temps) -> Temps {
        let block = &self.code.blocks[b];
        let inside = !leaves(self.code, b);
        self.code.items[block.start..block.end]
            .iter()
            .rev()
            .fold(out, |live, item| match kind(item) {
                Kind::Quiet | Kind::Label(_) => live,
                Kind::Other => ALL_TEMPS,
                Kind::Insn(insn) => step(live, temp_use(insn, inside, self.sp_moved, self.exits)),
            })
    }
}

impl Analysis for Backward<'_> {
    type Fact = Temps;

    fn join(&self, node: usize, from: &[Temps]) -> Option<Temps> {
        let boundary = boundary(self.code, node, self.exits);
        Some(from.iter().fold(boundary, |a, x| a | x))
    }

    fn transfer(&self, node: usize, out: &Temps, send: &mut dyn FnMut(usize, Temps)) {
        let live_in = self.live_in(node, *out);
        for &p in &self.preds[node] {
            send(p, live_in);
        }
    }
}

impl<'a> TempLiveness<'a> {
    /// Solves the temporaries' liveness over `code`'s blocks.
    pub fn of(code: &'a Code, exits: Exits<'a>) -> TempLiveness<'a> {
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
        let roots: Vec<usize> = (0..n).collect();
        let order = order(&succs, &roots, Direction::Backward);
        let sp_moved = code.moves_sp();
        let problem = Backward {
            code,
            sp_moved,
            exits,
            preds,
        };
        // Liveness only grows, so it settles; were it not to, all live.
        let out = match solve(&problem, &order) {
            Ok(sol) => sol
                .input
                .into_iter()
                .map(|i| i.unwrap_or(ALL_TEMPS))
                .collect(),
            Err(_) => vec![ALL_TEMPS; n],
        };
        TempLiveness {
            code,
            sp_moved,
            exits,
            out,
        }
    }

    /// The items that store to a temporary no way on reads before it is
    /// overwritten, in order.
    pub fn dead_stores(&self) -> Vec<usize> {
        let mut dead = Vec::new();
        for (b, block) in self.code.blocks.iter().enumerate() {
            let inside = !leaves(self.code, b);
            let mut live = self.out[b];
            for i in (block.start..block.end).rev() {
                live = match kind(&self.code.items[i]) {
                    Kind::Quiet | Kind::Label(_) => live,
                    Kind::Other => ALL_TEMPS,
                    Kind::Insn(insn) => {
                        let u = temp_use(insn, inside, self.sp_moved, self.exits);
                        if let TempUse::Store(n) = u
                            && live & 1 << n == 0
                        {
                            dead.push(i);
                        }
                        step(live, u)
                    }
                };
            }
        }
        dead.sort_unstable();
        dead
    }
}

/// The items of `code` a pass may delete as dead temporary stores, by
/// what `exits` says of its ways out: none in a section where some
/// relative jump's landing is not placed, and none a placed one reaches
/// over (its landing would move).
pub fn deletable_dead_stores(code: &Code, exits: Exits<'_>) -> Vec<usize> {
    if code.declines() {
        return Vec::new();
    }
    let reaches = code.reaches();
    if reaches.iter().any(Option::is_none) {
        return Vec::new();
    }
    TempLiveness::of(code, exits)
        .dead_stores()
        .into_iter()
        .filter(|i| {
            !reaches
                .iter()
                .flatten()
                .any(|(_, lo, hi)| (*lo..*hi).contains(i))
        })
        .collect()
}

/// A section's items less its dead temporary stores
/// ([`deletable_dead_stores`]). `uses` counts each word's occurrences in
/// all the program's text, as [`Code::build`] takes it.
pub fn without_dead_stores(
    items: Vec<Item>,
    uses: &HashMap<&str, usize>,
    exits: Exits<'_>,
) -> Vec<Item> {
    let code = Code::build(items, uses);
    let mut dead = deletable_dead_stores(&code, exits).into_iter().peekable();
    code.items
        .into_iter()
        .enumerate()
        .filter(|(i, _)| dead.next_if_eq(i).is_none())
        .map(|(_, item)| item)
        .collect()
}
