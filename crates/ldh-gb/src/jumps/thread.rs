//! A jump to a label whose first instruction is a plain `jp` or `jr` to
//! a label goes where the last of that chain goes: 4 M less a link. Every
//! chain is read from the section as it stands before any jump changes,
//! and no jump's size changes, so no link's own target moves under it.
//! A chain that comes back on itself is a loop that never leaves, and is
//! left as written. A `jr` is threaded only to a label of its own section
//! within reach.

use std::collections::HashSet;

use super::{Offsets, build, in_reach, label, plain_jump, quiet};
use crate::sm83::{Expr, Item, Mnemonic, Operand};

pub(super) fn run(mut items: Vec<Item>) -> Vec<Item> {
    let code = build(&items);
    let offsets = Offsets::of(&items);
    // The first instruction at or after item `t`, past labels and quiet
    // lines.
    let first = |t: usize| (t..items.len()).find(|&j| !label(&items[j]) && !quiet(&items[j]));
    let mut moves: Vec<(usize, Expr)> = Vec::new();
    for i in 0..items.len() {
        let Item::Insn(insn) = &items[i] else {
            continue;
        };
        let Some(mut at) = code.target(i) else {
            continue;
        };
        let mut seen = HashSet::from([i]);
        // The last link's target, and its label's item when in the section.
        let mut end: Option<(Expr, Option<usize>)> = None;
        let mut cycle = false;
        while let Some(j) = first(at)
            && let Some(to) = plain_jump(&items[j])
        {
            if !seen.insert(j) {
                cycle = true;
                break;
            }
            let next = code.target(j);
            end = Some((to.clone(), next));
            match next {
                Some(t) => at = t,
                None => break,
            }
        }
        let Some((to, t)) = end.filter(|_| !cycle) else {
            continue;
        };
        if to.0.starts_with('.') {
            continue;
        }
        let fits = match (insn.op, t) {
            (Mnemonic::Jr, Some(t)) => offsets.jr_offset(i, t, 2).is_some_and(in_reach),
            (Mnemonic::Jr, None) => false,
            _ => true,
        };
        if fits {
            moves.push((i, to));
        }
    }
    for (i, to) in moves {
        if let Item::Insn(insn) = &mut items[i] {
            match (&mut insn.x, &mut insn.y) {
                (_, Some(Operand::Imm(e))) | (Some(Operand::Imm(e)), None) => *e = to,
                _ => {}
            }
        }
    }
    items
}
