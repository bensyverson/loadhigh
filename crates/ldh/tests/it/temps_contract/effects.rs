//! What a compiled block does to the temporaries, for check.rs: each
//! load and store of one by its symbol or through `HL`, which is followed
//! through a section's blocks as the set of temporaries it may address.

use ldh_gb::sm83::{
    Code, Edge, Effects, Ind, Insn, Item, Kind, MemClass, Mnemonic, Operand, R8, R16, kind,
    temp_byte,
};

use super::check::ALL;

/// What an item does to the temporaries.
#[derive(Clone, Copy)]
pub(super) enum Eff {
    Load(u16),
    Store(u8),
}

/// The temporaries `HL` may address: the set, and whether it may hold
/// any other address.
pub(super) type Hl = (u16, bool);

pub(super) const HL_OTHER: Hl = (0, true);

pub(super) fn names_temp(s: &str) -> bool {
    s.contains("hT0") || s.contains("hWide")
}

/// The temporary `insn` loads into or stores from `A`, by its symbol.
pub(super) fn a_form(insn: &Insn) -> Option<Eff> {
    if !matches!(insn.op, Mnemonic::Ld | Mnemonic::Ldh) {
        return None;
    }
    match (&insn.x, &insn.y) {
        (Some(Operand::R8(R8::A)), Some(Operand::Mem(e))) => {
            temp_byte(e).map(|n| Eff::Load(1 << n))
        }
        (Some(Operand::Mem(e)), Some(Operand::R8(R8::A))) => temp_byte(e).map(Eff::Store),
        _ => None,
    }
}

/// The temporary `ld hl, T` points `HL` at.
pub(super) fn hl_at(insn: &Insn) -> Option<u8> {
    match (insn.op, &insn.x, &insn.y) {
        (Mnemonic::Ld, Some(Operand::R16(R16::Hl)), Some(Operand::Imm(e))) => temp_byte(e),
        _ => None,
    }
}

/// How far `insn` steps `HL`, when it steps it.
fn steps_hl(insn: &Insn) -> Option<i8> {
    let ind = [&insn.x, &insn.y].into_iter().find_map(|o| match o {
        Some(Operand::Ind(i)) => Some(*i),
        _ => None,
    });
    match (insn.op, &insn.x, ind) {
        (Mnemonic::Inc, Some(Operand::R16(R16::Hl)), _) | (_, _, Some(Ind::HlInc)) => Some(1),
        (Mnemonic::Dec, Some(Operand::R16(R16::Hl)), _) | (_, _, Some(Ind::HlDec)) => Some(-1),
        _ => None,
    }
}

fn step(set: u16, d: i8) -> Hl {
    let moved = if d > 0 { set << 1 } else { set >> 1 };
    // A step off either end addresses something else.
    let off = (d > 0 && set & (1 << 11) != 0) || (d < 0 && set & 1 != 0);
    (moved & ALL, off)
}

/// The effects of a block's items from `hl` at its start, and `HL` at its
/// end.
fn effects(items: &[Item], mut hl: Hl) -> (Vec<Eff>, Hl) {
    let mut out = Vec::new();
    for item in items {
        match kind(item) {
            Kind::Insn(insn) => {
                if let Some(e) = a_form(insn) {
                    out.push(e);
                    continue;
                }
                if let Some(k) = hl_at(insn) {
                    hl = (1 << k, false);
                    continue;
                }
                let Some(fx) = Effects::of(insn) else {
                    out.push(Eff::Load(ALL));
                    hl = HL_OTHER;
                    continue;
                };
                if fx.mem_read == Some(MemClass::Hl) {
                    out.push(Eff::Load(hl.0));
                } else if fx.mem_write == Some(MemClass::Hl) && !hl.1 && hl.0.count_ones() == 1 {
                    out.push(Eff::Store(hl.0.trailing_zeros() as u8));
                }
                hl = match steps_hl(insn) {
                    Some(d) => {
                        let (set, off) = step(hl.0, d);
                        (set, off || hl.1)
                    }
                    None if fx.writes.contains(R8::H) || fx.writes.contains(R8::L) => HL_OTHER,
                    None => hl,
                };
            }
            Kind::Other => {
                out.push(Eff::Load(ALL));
                hl = HL_OTHER;
            }
            Kind::Label(_) | Kind::Quiet => {}
        }
    }
    (out, hl)
}

pub(super) fn live_in(effs: &[Eff], out: u16) -> u16 {
    effs.iter().rev().fold(out, |live, e| match *e {
        Eff::Load(m) => live | m,
        Eff::Store(n) => live & !(1 << n),
    })
}

/// Each compiled block's effects, `HL` followed through the section's
/// blocks to the fixpoint (it only grows).
pub(super) fn section_effects(code: &Code) -> Vec<Vec<Eff>> {
    let n = code.blocks.len();
    let mut preds = vec![Vec::new(); n];
    for (b, block) in code.blocks.iter().enumerate() {
        for e in &block.edges {
            if let Edge::Fall(t) | Edge::Jump(t) | Edge::Cond(t) = *e {
                preds[t].push(b);
            }
        }
    }
    let mut out: Vec<Hl> = vec![(0, false); n];
    let mut ins: Vec<Hl> = vec![HL_OTHER; n];
    loop {
        let mut changed = false;
        for b in 0..n {
            let blk = &code.blocks[b];
            let start = preds[b]
                .iter()
                .fold(HL_OTHER, |a, p| (a.0 | out[*p].0, a.1 || out[*p].1));
            ins[b] = start;
            let (_, end) = effects(&code.items[blk.start..blk.end], start);
            let grown = (out[b].0 | end.0, out[b].1 || end.1);
            if grown != out[b] {
                out[b] = grown;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    (0..n)
        .map(|b| {
            let blk = &code.blocks[b];
            effects(&code.items[blk.start..blk.end], ins[b]).0
        })
        .collect()
}

pub(super) fn spellings_of(items: &[Item], out: &mut Vec<String>) {
    for item in items {
        let named = match item {
            Item::Insn(i) => a_form(i).is_none() && hl_at(i).is_none(),
            Item::Section(_) | Item::Comment(_) => false,
            _ => true,
        };
        if named && names_temp(&item.to_string()) {
            out.push(item.to_string());
        }
    }
}
