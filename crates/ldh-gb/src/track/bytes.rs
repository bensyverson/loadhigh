//! Bytes and temporaries held in `B` and `C` (Switches::hold_bytes; step
//! 4.6b, leaf xtKc8F; project/2026-11-27-typed-backend-design.md ▸ Step
//! 4.6 ▸ Plant, let the tracker prove, sweep): [`plant`] runs before the
//! tracker's walk, [`sweep`] after it.
//!
//! The plant puts `ld b, a` or `ld c, a` right after a load or store of
//! `A` to a byte the tracker remembers (work RAM at a constant address, a
//! temporary or hWide), where a load of the same byte follows before a
//! call, a return, `jp hl`, a line the table does not know or a label
//! something unseen may enter, with `A` written or a label passed between
//! (else the tracker serves it from `A` already). The register must be
//! dead there (sm83 live.rs, which takes `B` and `C` dead at an LIR
//! block's label, patterns.md §1), not taken by an earlier copy whose
//! reload has not come, and not written in the text before the reload;
//! of the two, the one whose next write is farther, `B` on a tie. A copy
//! of a dead register changes nothing the code reads, so the walk is the
//! only judge of where a reload may come from the register (walk.rs ▸
//! `drops`), at a join only where every way in holds it (meet.rs).
//!
//! Nothing goes inside a relative jump's reach or at its landing, and a
//! section with a relative jump whose landing is not placed gets
//! nothing. The plant reads only the section's text (step 4.1's rule):
//! a call is a call however it is spelled, so the measuring and placed
//! builds plant alike.
//!
//! The sweep deletes every `ld b, a` or `ld c, a` whose register is dead
//! after it in the tracker's output, outside every relative jump's span.

use std::collections::HashMap;

use crate::sm83::{
    Code, Effects, Flow, Insn, Item, Kind, Liveness, Mnemonic, Operand, Plain, R8, kind, temp_byte,
};

/// A byte the tracker remembers, as track.rs ▸ `Place` names it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Byte {
    Abs(u16),
    Temp(u8),
}

/// The byte a load (true) or store (false) of `A` names, when `item` is
/// one of a remembered byte.
fn access(item: &Item) -> Option<(Byte, bool)> {
    let Item::Insn(Insn {
        op: Mnemonic::Ld | Mnemonic::Ldh,
        x: Some(x),
        y: Some(y),
    }) = item
    else {
        return None;
    };
    let (mem, load) = match (x, y) {
        (Operand::R8(R8::A), Operand::Mem(e)) => (e, true),
        (Operand::Mem(e), Operand::R8(R8::A)) => (e, false),
        _ => return None,
    };
    let byte = match mem.plain()? {
        Plain::Abs(a) => Byte::Abs(a),
        Plain::Hram(_) => Byte::Temp(temp_byte(mem)?),
    };
    Some((byte, load))
}

/// What the plant reads of each item, computed once so that every
/// access looks ahead in constant time (a long call-free routine has
/// thousands of items).
struct Ahead {
    /// The next access after each item to the byte it accesses.
    next_access: Vec<Option<usize>>,
    /// The first item at or after each that ends what the tracker knows:
    /// a call, a restart, a return, `jp hl`, a line the table does not
    /// know, or a label something unseen may enter.
    next_stop: Vec<usize>,
    /// How many items before each are a label or may write `A`.
    unplain: Vec<usize>,
    /// For `B` and `C`, the first item at or after each that writes it or
    /// may (a call, a restart, a line the table does not know).
    next_write: [Vec<usize>; 2],
    /// Items before which nothing may be inserted: inside a relative
    /// jump's reach, or at its landing.
    blocked: Vec<bool>,
}

impl Ahead {
    fn of(code: &Code, reaches: &[Option<(usize, usize, usize)>]) -> Ahead {
        let n = code.items.len();
        let mut a = Ahead {
            next_access: vec![None; n],
            next_stop: vec![n; n + 1],
            unplain: vec![0; n + 1],
            next_write: [vec![n; n + 1], vec![n; n + 1]],
            blocked: vec![false; n + 1],
        };
        let mut seen: HashMap<Byte, usize> = HashMap::new();
        for j in (0..n).rev() {
            let item = &code.items[j];
            let effects = match kind(item) {
                Kind::Insn(insn) => Effects::of(insn),
                _ => None,
            };
            let stop = match kind(item) {
                Kind::Quiet => false,
                Kind::Other => true,
                Kind::Label(_) => code
                    .block_at(j)
                    .is_none_or(|b| b.entry.named || b.entry.tainted || b.entry.odd),
                Kind::Insn(_) => effects.is_none_or(|e| {
                    matches!(
                        e.flow,
                        Flow::Call | Flow::CondCall | Flow::Reset | Flow::Return | Flow::JumpHl
                    )
                }),
            };
            a.next_stop[j] = if stop { j } else { a.next_stop[j + 1] };
            for (k, r) in [R8::B, R8::C].into_iter().enumerate() {
                let writes = match kind(item) {
                    Kind::Quiet | Kind::Label(_) => false,
                    Kind::Other => true,
                    Kind::Insn(_) => effects.is_none_or(|e| {
                        e.writes.contains(r)
                            || matches!(e.flow, Flow::Call | Flow::CondCall | Flow::Reset)
                    }),
                };
                a.next_write[k][j] = if writes { j } else { a.next_write[k][j + 1] };
            }
            if let Some((byte, _)) = access(item) {
                a.next_access[j] = seen.get(&byte).copied();
                seen.insert(byte, j);
            }
        }
        for j in 0..n {
            let breaks = match kind(&code.items[j]) {
                Kind::Label(_) => true,
                Kind::Insn(insn) => Effects::of(insn).is_none_or(|e| e.writes.contains(R8::A)),
                _ => false,
            };
            a.unplain[j + 1] = a.unplain[j] + usize::from(breaks);
        }
        for r in reaches {
            match *r {
                // Forward: from the item after the jump to its landing;
                // back: from the landing to the jump.
                Some((_, lo, hi)) => a.blocked[lo..=hi.min(n)].fill(true),
                None => a.blocked.fill(true),
            }
        }
        a
    }

    /// The load of the byte item `i` accesses that comes next, before
    /// anything ends what the tracker knows or another access to it; None
    /// where `A` would still hold it there.
    fn reload(&self, code: &Code, i: usize) -> Option<usize> {
        let j = self.next_access[i]?;
        let (_, load) = access(&code.items[j])?;
        (load && self.next_stop[i + 1] > j && self.unplain[j] > self.unplain[i + 1]).then_some(j)
    }
}

/// The section's items with a copy of each byte worth holding planted.
/// `all` counts the words of all the code, where a label may be named.
pub(super) fn plant(section: &[Item], all: &HashMap<&str, usize>) -> Vec<Item> {
    let code = Code::build(section.to_vec(), all);
    let reaches = code.reaches();
    if code.declines() || reaches.iter().any(Option::is_none) {
        return code.items;
    }
    let live = Liveness::of(&code);
    let ahead = Ahead::of(&code, &reaches);
    // Where each register's last copy is read again, for B and C.
    let mut busy = [0usize; 2];
    let mut plants: Vec<Option<R8>> = vec![None; code.items.len()];
    for (i, plant) in plants.iter_mut().enumerate() {
        let pos = i + 1;
        let Some(j) = ahead.reload(&code, i) else {
            continue;
        };
        if ahead.blocked[pos] {
            continue;
        }
        let mut best: Option<(usize, R8, usize)> = None;
        for (n, r) in [R8::B, R8::C].into_iter().enumerate() {
            if busy[n] > i || live.live_reg(pos, r) {
                continue;
            }
            let w = ahead.next_write[n][pos];
            if w > j && best.is_none_or(|(_, _, bw)| w > bw) {
                best = Some((n, r, w));
            }
        }
        if let Some((n, r, _)) = best {
            busy[n] = j;
            *plant = Some(r);
        }
    }
    let mut out = Vec::with_capacity(code.items.len());
    for (item, r) in code.items.into_iter().zip(plants) {
        out.push(item);
        if let Some(r) = r {
            out.push(Item::Insn(Insn::ld_r(r, R8::A)));
        }
    }
    out
}

/// Whether item `pos` may be deleted without moving a relative jump's
/// landing: it lies outside every jump's span.
fn deletable(reaches: &[Option<(usize, usize, usize)>], pos: usize) -> bool {
    reaches.iter().all(|r| match *r {
        Some((_, a, b)) => !(a <= pos && pos < b),
        None => false,
    })
}

/// The tracker's output with every `ld b, a` and `ld c, a` whose register
/// nothing reads after it taken out.
pub(super) fn sweep(items: Vec<Item>, all: &HashMap<&str, usize>) -> Vec<Item> {
    let copy = |item: &Item| {
        [R8::B, R8::C]
            .into_iter()
            .find(|r| *item == Item::Insn(Insn::ld_r(*r, R8::A)))
    };
    if !items.iter().any(|i| copy(i).is_some()) {
        return items;
    }
    let code = Code::build(items, all);
    let reaches = code.reaches();
    if code.declines() {
        return code.items;
    }
    let live = Liveness::of(&code);
    let gone: Vec<bool> = (0..code.items.len())
        .map(|i| {
            copy(&code.items[i]).is_some_and(|r| !live.live_reg(i + 1, r)) && deletable(&reaches, i)
        })
        .collect();
    code.items
        .into_iter()
        .zip(gone)
        .filter(|(_, g)| !g)
        .map(|(item, _)| item)
        .collect()
}
