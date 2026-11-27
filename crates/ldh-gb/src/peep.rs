//! An SM83 peephole pass over the emitted scripts' and routines' code,
//! one of the research's compiler-only candidates (rulings ▸
//! Ninety-second round 9; project/2026-11-15-gb-optimizations-research.md,
//! item 4): the rows each load their operands, so one row's store is often
//! the next row's load of the same byte. With no label between them,
//! nothing else can run between the two instructions but an interrupt,
//! and the interrupt handlers touch neither LIR's temporaries nor the
//! game's state, so the second needs not run:
//!
//! - `ld [X], a` then `ld a, [X]` (and `ldh`): A already holds it;
//! - `ld a, [X]` twice: the second loads what A holds;
//! - `jp L` straight before `L:`: the jump goes where the code falls.
//!
//! `X` is only a temporary (`hT0 + n`), the wide scratch (`hWide + n`) or a
//! work RAM address: never an I/O register, whose read may differ.
//!
//! It reads the typed instructions (sm83), so a change to how a row spells
//! an instruction cannot quietly turn a rewrite off.

use crate::sm83::{Expr, Insn, Item, Mnemonic, Operand, R8, parse_text, print_text};

/// `code` with the rewrites made.
pub(crate) fn run(code: &str) -> String {
    let (items, newline) = parse_text(code);
    let mut out: Vec<&Item> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        if let Some(prev) = out.last()
            && (reloads(prev, item) || (item == *prev && load(item).is_some()))
        {
            continue;
        }
        if let Item::Insn(jump) = item
            && let Some(target) = lone_jump(jump)
            && items
                .get(i + 1)
                .is_some_and(|next| label(next) == Some(&target.0))
        {
            continue;
        }
        out.push(item);
    }
    let kept: Vec<Item> = out.into_iter().cloned().collect();
    print_text(&kept, newline)
}

/// The place `item` loads A from (`ld a, [X]` or `ldh a, [X]`), and which
/// of the two it is.
fn load(item: &Item) -> Option<(Mnemonic, &Expr)> {
    let Item::Insn(Insn {
        op: op @ (Mnemonic::Ld | Mnemonic::Ldh),
        x: Some(Operand::R8(R8::A)),
        y: Some(Operand::Mem(place)),
    }) = item
    else {
        return None;
    };
    place.plain().map(|_| (*op, place))
}

/// Whether `item` loads A from the place `prev` just stored A to.
fn reloads(prev: &Item, item: &Item) -> bool {
    let Some((op, place)) = load(item) else {
        return false;
    };
    matches!(
        prev,
        Item::Insn(Insn {
            op: pop,
            x: Some(Operand::Mem(stored)),
            y: Some(Operand::R8(R8::A)),
        }) if *pop == op && stored == place
    )
}

/// The target of a `jp` with no condition.
fn lone_jump(insn: &Insn) -> Option<&Expr> {
    match insn {
        Insn {
            op: Mnemonic::Jp,
            x: Some(Operand::Imm(target)),
            y: None,
        } => Some(target),
        _ => None,
    }
}

/// The label `item` defines, when it is a label.
fn label(item: &Item) -> Option<&String> {
    match item {
        Item::Label { name, .. } if !name.is_empty() => Some(name),
        _ => None,
    }
}
