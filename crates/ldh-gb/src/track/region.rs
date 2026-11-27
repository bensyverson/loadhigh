//! Where a pointer is held in `DE` (Switches::hold_de; step 4.6a, leaf
//! apJsSU; project/2026-11-27-typed-backend-design.md ▸ Step 4.6 ▸ The
//! region): [`plant`] runs before the tracker's walk, [`sweep`] after it,
//! and hold.rs's rewrites in between use what the plant set up.
//!
//! A region begins right after a prologue for a pointer cell X, where
//! `HL` is X's pointee plus the prologue's offset: `push de` / `ld d, h` /
//! `ld e, l` go there. It holds every position reachable from there
//! without crossing a barrier: a call, a restart, a return, `jp hl`, a
//! jump out of the section, a line the table does not know, any stack
//! access (`saved_hl`'s `pop hl` / `push hl` reads the stack's top), and
//! any read or write of `D` or `E`. A block belongs to it only when every
//! way in is from the region's own text and its label is entered from
//! nowhere unseen; a jump back to the block the region begins in forms no
//! region, since it would push again. `pop de` goes before each barrier
//! the region reaches, before a jump that leaves it (a conditional one
//! only when both its ways leave), and where it falls into a block
//! outside. Nothing is inserted inside a relative jump's reach, and a
//! section with a relative jump whose landing is not placed gets nothing.
//!
//! Each cell's candidate regions are scored by what the tracker may save
//! (X's prologues after another pointer took `HL`: a copy through `[de]`
//! about 17 M, an A1 from `DE` about 5) against 9 M for the push, the two
//! loads and a pop; the best that do not overlap are planted. The score
//! reads only the section's text (step 4.1's rule), so the measuring and
//! placed builds plant alike.
//!
//! The score is a guess at what the tracker will do: sweep.rs weighs
//! what it did, and the plant is made again with the regions that paid.

use std::collections::{HashMap, HashSet};

use super::ind;
use crate::sm83::{
    Code, Edge, Effects, Flow, Insn, Item, Kind, MemClass, Mnemonic, Operand, R8, R16, RegSet, kind,
};

fn de_regs() -> RegSet {
    RegSet::of(R8::D).union(RegSet::of(R8::E))
}

fn push_de() -> Insn {
    Insn::op1(Mnemonic::Push, Operand::R16(R16::De))
}

pub(super) fn pop_de() -> Insn {
    Insn::op1(Mnemonic::Pop, Operand::R16(R16::De))
}

/// What the plant writes after the prologue.
pub(super) fn entry() -> [Insn; 3] {
    [
        push_de(),
        Insn::ld_r(R8::D, R8::H),
        Insn::ld_r(R8::E, R8::L),
    ]
}

/// Whether the item ends a region before it.
pub(super) fn barrier(item: &Item) -> bool {
    leaves(item, true)
}

/// Whether the item ends a region before it, with `de`, for touching `D`
/// or `E` too (sweep.rs reads the tracker's output, where the region's
/// own steps write them).
pub(super) fn leaves(item: &Item, de: bool) -> bool {
    let insn = match kind(item) {
        Kind::Quiet | Kind::Label(_) => return false,
        Kind::Other => return true,
        Kind::Insn(insn) => insn,
    };
    let Some(e) = Effects::of(insn) else {
        return true;
    };
    let stack = |m: Option<MemClass>| m == Some(MemClass::Stack);
    !matches!(e.flow, Flow::Next | Flow::Jump | Flow::CondJump)
        || e.reads.has_sp()
        || e.writes.has_sp()
        || stack(e.mem_read)
        || stack(e.mem_write)
        || (de && (e.reads.meets(de_regs()) || e.writes.meets(de_regs())))
}

/// Whether an item may be inserted before item `pos` without moving a
/// relative jump's landing: not between the jump and where it lands.
fn insertable(reaches: &[Option<(usize, usize, usize)>], pos: usize) -> bool {
    reaches.iter().all(|r| match *r {
        Some((j, a, b)) if b > j => !(a <= pos && pos < b),
        Some((_, a, b)) => !(a < pos && pos <= b),
        None => false,
    })
}

/// The block holding item `i`.
pub(super) fn block_of(code: &Code, i: usize) -> Option<usize> {
    let b = code
        .blocks
        .partition_point(|b| b.start <= i)
        .checked_sub(1)?;
    (i < code.blocks[b].end).then_some(b)
}

/// Whether `want` is written before it is read on every way on from item
/// `i`: a call, a return, a jump out of the section, the section's end
/// or a line the table does not know reads everything.
pub(super) fn dead(code: &Code, i: usize, want: RegSet) -> bool {
    let mut seen: HashSet<(usize, RegSet)> = HashSet::new();
    let mut todo = vec![(i, want)];
    while let Some((at, mut pending)) = todo.pop() {
        if !seen.insert((at, pending)) {
            continue;
        }
        let Some(b) = block_of(code, at) else {
            return false;
        };
        let block = &code.blocks[b];
        let mut done = false;
        for item in &code.items[at..block.end] {
            match kind(item) {
                Kind::Quiet | Kind::Label(_) => {}
                Kind::Other => return false,
                Kind::Insn(insn) => {
                    let Some(e) = Effects::of(insn) else {
                        return false;
                    };
                    if e.reads.meets(pending)
                        || !matches!(e.flow, Flow::Next | Flow::Jump | Flow::CondJump)
                    {
                        return false;
                    }
                    pending = pending.minus(e.writes);
                    if pending.is_empty() {
                        done = true;
                        break;
                    }
                }
            }
        }
        if done {
            continue;
        }
        if block.edges.is_empty() {
            return false;
        }
        for e in &block.edges {
            match *e {
                Edge::Fall(s) | Edge::Jump(s) | Edge::Cond(s) => {
                    todo.push((code.blocks[s].start, pending));
                }
                Edge::Out => return false,
            }
        }
    }
    true
}

/// A region the plant may plant.
struct Region {
    /// Where `push de` goes.
    entry: usize,
    /// Where each `pop de` goes.
    pops: Vec<usize>,
    /// The items it covers, as ranges.
    ranges: Vec<(usize, usize)>,
    score: i32,
}

impl Region {
    fn covers(&self, i: usize) -> bool {
        self.ranges.iter().any(|&(lo, hi)| lo <= i && i < hi)
    }

    fn overlaps(&self, o: &Region) -> bool {
        self.ranges
            .iter()
            .any(|&(lo, hi)| o.ranges.iter().any(|&(a, b)| lo < b && a < hi))
    }
}

struct Plan<'a> {
    code: &'a Code,
    preds: Vec<Vec<usize>>,
    reaches: Vec<Option<(usize, usize, usize)>>,
    /// The cell of the prologue covering each item.
    owner: Vec<Option<u16>>,
}

impl Plan<'_> {
    /// The first barrier at or after `from` in block `b`, or its last
    /// instruction when that leaves the section, or its end when nothing
    /// follows it.
    fn cut(&self, b: usize, from: usize) -> Option<usize> {
        let block = &self.code.blocks[b];
        let items = &self.code.items;
        if let Some(j) = (from..block.end).find(|&j| barrier(&items[j])) {
            return Some(j);
        }
        if block.edges.contains(&Edge::Out) {
            return (from..block.end)
                .rev()
                .find(|&j| matches!(kind(&items[j]), Kind::Insn(_)));
        }
        block.edges.is_empty().then_some(block.end)
    }

    /// The region that begins after the prologue for `cell` ending before
    /// item `e`, if one may.
    fn region(&self, e: usize, cell: u16) -> Option<Region> {
        let blocks = &self.code.blocks;
        let b0 = block_of(self.code, e)?;
        let from = |b: usize| if b == b0 { e } else { blocks[b].start };
        let cuts: Vec<Option<usize>> = (0..blocks.len()).map(|b| self.cut(b, from(b))).collect();
        let mut held = vec![false; blocks.len()];
        held[b0] = true;
        let mut todo = vec![b0];
        while let Some(b) = todo.pop() {
            if cuts[b].is_some() {
                continue;
            }
            for t in targets(&blocks[b].edges) {
                if t != b0 && !held[t] {
                    held[t] = true;
                    todo.push(t);
                }
            }
        }
        // Keep only blocks every way into which is the region's, and a
        // conditional jump's two ways both in or both out.
        let through = |held: &[bool], b: usize| held[b] && cuts[b].is_none();
        loop {
            let mut changed = false;
            for b in 0..blocks.len() {
                if !held[b] || b == b0 {
                    continue;
                }
                let e = &blocks[b].entry;
                let open = blocks[b].label.is_some() && (e.named || e.tainted || e.odd);
                if open || self.preds[b].iter().any(|&p| !through(&held, p)) {
                    held[b] = false;
                    changed = true;
                }
            }
            for (b, block) in blocks.iter().enumerate() {
                if !through(&held, b) {
                    continue;
                }
                let ways: Vec<usize> = targets(&block.edges).collect();
                if ways.len() == 2 && held[ways[0]] != held[ways[1]] {
                    for w in ways {
                        if w != b0 && held[w] {
                            held[w] = false;
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut pops = Vec::new();
        let mut ranges = Vec::new();
        for b in (0..blocks.len()).filter(|&b| held[b]) {
            ranges.push((from(b), cuts[b].unwrap_or(blocks[b].end)));
            if let Some(q) = cuts[b] {
                pops.push(q);
                continue;
            }
            let ways: Vec<usize> = targets(&blocks[b].edges).collect();
            if ways.contains(&b0) {
                // A way back to where the region begins.
                return None;
            }
            if ways.iter().all(|&w| held[w]) {
                continue;
            }
            let last = (blocks[b].start..blocks[b].end)
                .rev()
                .find(|&j| matches!(kind(&self.code.items[j]), Kind::Insn(_)));
            let jumps = last.and_then(|j| match kind(&self.code.items[j]) {
                Kind::Insn(i) => Effects::of(i).map(|e| (j, e.flow)),
                _ => None,
            });
            match jumps {
                Some((j, Flow::Jump | Flow::CondJump)) => pops.push(j),
                _ => pops.push(blocks[b].end),
            }
        }
        if !std::iter::once(e)
            .chain(pops.iter().copied())
            .all(|p| insertable(&self.reaches, p))
        {
            return None;
        }
        // In half M: a saving in a block every way through the region
        // passes counts whole, any other half, against the 9 M every way
        // pays.
        let exits: Vec<bool> = (0..blocks.len())
            .map(|b| held[b] && (cuts[b].is_some() || targets(&blocks[b].edges).any(|w| !held[w])))
            .collect();
        let mut score = -18;
        for b in (0..blocks.len()).filter(|&b| held[b]) {
            let saved: i32 = (from(b)..cuts[b].unwrap_or(blocks[b].end))
                .filter_map(|q| self.benefit(q, cell))
                .sum();
            if saved > 0 {
                let certain = b == b0 || !escapes(blocks, &held, &exits, b0, b);
                score += if certain { 2 * saved } else { saved };
            }
        }
        Some(Region {
            entry: e,
            pops,
            ranges,
            score,
        })
    }

    /// What holding `cell` in `DE` may save at a prologue at item `q`, if
    /// one for `cell` begins there.
    fn benefit(&self, q: usize, cell: u16) -> Option<i32> {
        let items = &self.code.items;
        let p = ind::parse(&items[q..]).filter(|p| p.ptr == cell)?;
        // Whether another pointer, or anything else, took `HL` since the
        // last prologue for `cell`, reading back to the block's label;
        // the tracker follows `inc hl` and `dec hl` (ind.rs).
        let steps = |i: &Insn| {
            matches!(i.op, Mnemonic::Inc | Mnemonic::Dec) && i.x == Some(Operand::R16(R16::Hl))
        };
        let taken = (0..q)
            .rev()
            .find_map(|j| match kind(&items[j]) {
                Kind::Label(_) | Kind::Other => Some(true),
                Kind::Quiet => None,
                Kind::Insn(insn) if steps(insn) => None,
                Kind::Insn(insn) => {
                    let w = Effects::of(insn).map_or(RegSet::of(R8::H), |e| e.writes);
                    (w.contains(R8::H) || w.contains(R8::L)).then(|| self.owner[j] != Some(cell))
                }
            })
            .unwrap_or(true);
        if !taken {
            return Some(0);
        }
        let next = match items.get(q + p.len) {
            Some(Item::Insn(i)) => Some(i.to_string()),
            _ => None,
        };
        Some(match next.as_deref() {
            Some("ld a, [hl]") => 17,
            Some("ld [hl], b" | "ld [hl], c") => 16,
            _ if p.k == 0 => 6,
            _ => 5,
        })
    }
}

/// Whether some way from block `b0` leaves the region (`held`, whose
/// `exits` are where it may end) without passing block `avoid`.
pub(super) fn escapes(
    blocks: &[crate::sm83::Block],
    held: &[bool],
    exits: &[bool],
    b0: usize,
    avoid: usize,
) -> bool {
    let mut seen = vec![false; blocks.len()];
    let mut todo = vec![b0];
    seen[b0] = true;
    while let Some(b) = todo.pop() {
        if exits[b] {
            return true;
        }
        for t in targets(&blocks[b].edges) {
            if held[t] && t != avoid && !seen[t] {
                seen[t] = true;
                todo.push(t);
            }
        }
    }
    false
}

/// The blocks an edge list goes to in the section.
pub(super) fn targets(edges: &[Edge]) -> impl Iterator<Item = usize> + '_ {
    edges.iter().filter_map(|e| match *e {
        Edge::Fall(s) | Edge::Jump(s) | Edge::Cond(s) => Some(s),
        Edge::Out => None,
    })
}

/// The section's items with each region worth holding a pointer in `DE`
/// planted. `all` counts the words of all the code, where a label may be
/// named. With `keep`, only the regions it marks, of those planted
/// without it in text order (sweep.rs ▸ `paying`).
pub(super) fn plant(
    section: &[Item],
    all: &HashMap<&str, usize>,
    keep: Option<&[bool]>,
) -> Vec<Item> {
    let code = Code::build(section.to_vec(), all);
    let reaches = code.reaches();
    if code.opaque_relative || reaches.iter().any(Option::is_none) {
        return code.items;
    }
    let mut prologues = Vec::new();
    let mut owner = vec![None; code.items.len()];
    for q in 0..code.items.len() {
        if let Some(p) = ind::parse(&code.items[q..]) {
            owner[q..q + p.len].fill(Some(p.ptr));
            prologues.push((q, p));
        }
    }
    if prologues.len() < 2 {
        return code.items;
    }
    let mut preds = vec![Vec::new(); code.blocks.len()];
    for (b, block) in code.blocks.iter().enumerate() {
        for t in targets(&block.edges) {
            preds[t].push(b);
        }
    }
    let plan = Plan {
        code: &code,
        preds,
        reaches,
        owner,
    };
    let mut found: Vec<(u16, Region)> = Vec::new();
    for (q, p) in &prologues {
        // A later prologue in a region of the same cell would begin one
        // that region already holds.
        if found.iter().any(|(c, r)| *c == p.ptr && r.covers(*q)) {
            continue;
        }
        if let Some(r) = plan.region(q + p.len, p.ptr) {
            found.push((p.ptr, r));
        }
    }
    found.retain(|(_, r)| r.score > 0);
    found.sort_by_key(|(_, r)| (-r.score, r.entry));
    let mut chosen: Vec<Region> = Vec::new();
    for (_, r) in found {
        if !chosen.iter().any(|c| c.overlaps(&r)) {
            chosen.push(r);
        }
    }
    chosen.sort_by_key(|r| r.entry);
    if let Some(keep) = keep {
        let mut k = keep.iter();
        chosen.retain(|_| k.next().copied().unwrap_or(false));
    }
    if chosen.is_empty() {
        return code.items;
    }
    let mut pops = vec![0usize; code.items.len() + 1];
    let mut pushes = vec![false; code.items.len() + 1];
    for r in &chosen {
        pushes[r.entry] = true;
        for &p in &r.pops {
            pops[p] += 1;
        }
    }
    let mut out = Vec::with_capacity(code.items.len() + 4 * chosen.len());
    for (i, item) in code.items.into_iter().enumerate() {
        out.extend(std::iter::repeat_n(Item::Insn(pop_de()), pops[i]));
        if pushes[i] {
            out.extend(entry().into_iter().map(Item::Insn));
        }
        out.push(item);
    }
    let end = pops.len() - 1;
    out.extend(std::iter::repeat_n(Item::Insn(pop_de()), pops[end]));
    out
}
