//! What the tracker made of each region region.rs planted (Switches::
//! hold_de; step 4.6a): [`paying`] weighs, after a first walk, what it
//! read through `DE` against what the region costs, so the plant can be
//! made again with only the regions that paid; [`sweep`] takes out a
//! planted region whose `DE` nothing read.
//!
//! A region's reads are the instructions between its push and its pops
//! that read `D` or `E`: a byte through `[de]` saves about 17 M (a prologue
//! and the step the other pointer's next prologue makes instead), an A1
//! from `DE` about 5. As in the plant's score, a read in a block every way
//! through the region passes counts whole and any other half, against
//! the 9 M every way pays.

use std::collections::{HashMap, HashSet};

use super::region::{block_of, entry, escapes, leaves, pop_de};
use crate::sm83::{Code, Edge, Effects, Ind, Item, Kind, Operand, R8, RegSet, kind};

/// The items between a planted push and its pops.
struct Trace {
    pops: Vec<usize>,
    /// The instructions reading `D` or `E`, with their blocks.
    reads: Vec<(usize, usize)>,
    /// The blocks it covers, and those it ends in.
    held: Vec<bool>,
    exits: Vec<bool>,
}

fn de_regs() -> RegSet {
    RegSet::of(R8::D).union(RegSet::of(R8::E))
}

/// The region going on from item `i`; None where a way on leaves it
/// other than by its `pop de`.
fn trace(code: &Code, i: usize) -> Option<Trace> {
    let pop = Item::Insn(pop_de());
    let n = code.blocks.len();
    let mut t = Trace {
        pops: Vec::new(),
        reads: Vec::new(),
        held: vec![false; n],
        exits: vec![false; n],
    };
    let mut seen = HashSet::new();
    let mut todo = vec![i];
    while let Some(at) = todo.pop() {
        if !seen.insert(at) {
            continue;
        }
        let b = block_of(code, at)?;
        t.held[b] = true;
        let block = &code.blocks[b];
        let mut ended = false;
        for (j, item) in code.items.iter().enumerate().take(block.end).skip(at) {
            if *item == pop {
                t.pops.push(j);
                t.exits[b] = true;
                ended = true;
                break;
            }
            let reads_de = match kind(item) {
                Kind::Insn(insn) => Effects::of(insn).is_some_and(|e| e.reads.meets(de_regs())),
                _ => false,
            };
            if leaves(item, false) {
                return None;
            }
            if reads_de {
                t.reads.push((j, b));
            }
        }
        if ended {
            continue;
        }
        if block.edges.is_empty() {
            return None;
        }
        for e in &block.edges {
            match *e {
                Edge::Fall(s) | Edge::Jump(s) | Edge::Cond(s) => todo.push(code.blocks[s].start),
                Edge::Out => return None,
            }
        }
    }
    t.pops.sort_unstable();
    t.pops.dedup();
    Some(t)
}

/// Where each planted region begins, in text order.
fn planted(items: &[Item]) -> Vec<usize> {
    let planted = entry().map(Item::Insn);
    (0..items.len())
        .filter(|&i| items[i..].starts_with(&planted))
        .collect()
}

/// For each region planted in `items` (the tracker's output), in text
/// order, whether what the tracker read through `DE` there pays for it.
pub(super) fn paying(items: &[Item], all: &HashMap<&str, usize>) -> Vec<bool> {
    let starts = planted(items);
    if starts.is_empty() {
        return Vec::new();
    }
    let code = Code::build(items.to_vec(), all);
    starts
        .into_iter()
        .map(|s| {
            let Some(t) = trace(&code, s + 3) else {
                return true;
            };
            let Some(b0) = block_of(&code, s) else {
                return true;
            };
            // In half M, as region.rs scores a plant.
            let mut score = -18;
            for &(j, b) in &t.reads {
                let Kind::Insn(insn) = kind(&code.items[j]) else {
                    continue;
                };
                let through = [&insn.x, &insn.y]
                    .iter()
                    .any(|o| matches!(o, Some(Operand::Ind(Ind::De))));
                let a1 = *insn == crate::sm83::Insn::ld_r(R8::H, R8::D);
                let saved = if through {
                    17
                } else if a1 {
                    5
                } else {
                    0
                };
                let certain = b == b0 || !escapes(&code.blocks, &t.held, &t.exits, b0, b);
                score += if certain { 2 * saved } else { 0 };
            }
            score > 0
        })
        .collect()
}

/// Whether item `pos` may be deleted without moving a relative jump's
/// landing: it lies outside every jump's span.
fn deletable(reaches: &[Option<(usize, usize, usize)>], pos: usize) -> bool {
    reaches.iter().all(|r| match *r {
        Some((_, a, b)) => !(a <= pos && pos < b),
        None => false,
    })
}

/// The tracker's output with every planted region whose `DE` nothing
/// reads taken out.
pub(super) fn sweep(items: Vec<Item>, all: &HashMap<&str, usize>) -> Vec<Item> {
    let starts = planted(&items);
    if starts.is_empty() {
        return items;
    }
    let code = Code::build(items, all);
    let reaches = code.reaches();
    let mut gone: HashSet<usize> = HashSet::new();
    for s in starts {
        let Some(t) = trace(&code, s + 3).filter(|t| t.reads.is_empty()) else {
            continue;
        };
        let all_of: Vec<usize> = (s..s + 3).chain(t.pops).collect();
        if all_of.iter().all(|&p| deletable(&reaches, p)) {
            gone.extend(all_of);
        }
    }
    code.items
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !gone.contains(i))
        .map(|(_, item)| item)
        .collect()
}
