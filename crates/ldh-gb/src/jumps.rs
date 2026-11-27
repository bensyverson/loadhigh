//! Jumps (project/2026-11-27-typed-backend-design.md ▸ Step 4.5), each
//! behind its own switch in track.rs's `Switches`, in this order:
//!
//! - **thread** (thread.rs): a jump to a label whose first instruction is
//!   a plain jump goes where the last of a chain of them goes, so that
//!   layout sees where each jump really goes;
//! - **layout** (layout.rs): a not-taken `jp cc, A` before `jp B` is one
//!   `jp !cc, B`, with A's run of code moved after it when nothing falls
//!   into that run; a jump to the label that follows it goes;
//! - **relax** (relax.rs): a `jp` to a label of its own section within
//!   reach is a `jr`.
//!
//! They run over the scripts' and routines' sections after the register
//! tracker, so it never meets a `jr` or a moved run of theirs: its facts
//! are already spent in its rewrites, and each of these keeps every way
//! into every label as it was. Each choice reads only its own section's
//! text, so the bank plan's measuring build and its placed build, which
//! emit a section's text alike but for equal-sized call targets, make the
//! same choices and give each section the same size (Step 4.1's rule). A
//! section holding a relative jump whose landing the table's sizes cannot
//! place is left as written, and no size within an `@`-relative jump's
//! reach changes.

use std::collections::HashMap;

use crate::sm83::{Code, Cond, Effects, Insn, Item, Mnemonic, Operand, parse_text, print_text};

mod layout;
mod relax;
mod thread;

/// The jump rewrites over the scripts' and routines' sections of `code`,
/// under the switches in force.
pub fn run(code: &str) -> String {
    let sw = crate::track::switches();
    if !(sw.layout || sw.thread || sw.relax) {
        return code.to_owned();
    }
    let (items, newline) = parse_text(code);
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    let mut i = 0;
    while i < items.len() {
        let start = i;
        i += 1;
        while i < items.len() && !matches!(items[i], Item::Section(_)) {
            i += 1;
        }
        let section = items[start..i].to_vec();
        match &section[0] {
            Item::Section(header) if header.ends_with(crate::rom0::BANK1) => {
                out.extend(rewrite(section, sw));
            }
            _ => out.extend(section),
        }
    }
    print_text(&out, newline)
}

fn rewrite(mut items: Vec<Item>, sw: crate::track::Switches) -> Vec<Item> {
    let code = build(&items);
    if code.opaque_relative || code.reaches().iter().any(Option::is_none) {
        return items;
    }
    if sw.thread {
        items = thread::run(items);
    }
    if sw.layout {
        items = layout::run(items);
    }
    if sw.relax {
        items = relax::run(items);
    }
    items
}

/// The section's blocks, for its jump targets and relative reaches; no
/// pass here reads how a label is entered.
fn build(items: &[Item]) -> Code {
    Code::build(items.to_vec(), &HashMap::new())
}

/// The bytes `item` assembles to, when this knows them.
fn size(item: &Item) -> Option<u32> {
    match item {
        Item::Insn(i) => Effects::of(i).map(|e| u32::from(e.cost.bytes)),
        Item::Label { .. } | Item::Comment(_) | Item::Blank | Item::Section(_) => Some(0),
        Item::Assert(s) if !s.contains('@') => Some(0),
        _ => None,
    }
}

/// Each item's address from the section's start, and how many items of
/// unknown size come before it: two items' distance is known when the
/// counts agree.
struct Offsets {
    at: Vec<i64>,
    unknown: Vec<u32>,
}

impl Offsets {
    fn of(items: &[Item]) -> Offsets {
        let (mut at, mut unknown) = (Vec::with_capacity(items.len() + 1), Vec::new());
        let (mut a, mut u) = (0i64, 0u32);
        for item in items {
            at.push(a);
            unknown.push(u);
            match size(item) {
                Some(n) => a += i64::from(n),
                None => u += 1,
            }
        }
        at.push(a);
        unknown.push(u);
        Offsets { at, unknown }
    }

    /// The offset a `jr` at item `i` would have to item `t`, if `i` were
    /// a `jr` and every other size stayed; None when an item between has
    /// no known size.
    fn jr_offset(&self, i: usize, t: usize, size_i: i64) -> Option<i64> {
        let (lo, hi) = (i.min(t), i.max(t));
        if self.unknown[lo] != self.unknown[hi] {
            return None;
        }
        // The jump's end as a `jr`, and the label, which moves with the
        // jump's shrinking when it lies after it.
        let shrink = size_i - 2;
        let to = self.at[t] - if t > i { shrink } else { 0 };
        Some(to - (self.at[i] + 2))
    }
}

/// Whether a `jr` reaches that offset.
fn in_reach(offset: i64) -> bool {
    (-128..=127).contains(&offset)
}

/// The items a relative jump's landing depends on: for each, the jump
/// and every item between it and its landing, both included, as an
/// inclusive range.
fn reach_spans(code: &Code) -> Vec<(usize, usize)> {
    code.reaches()
        .into_iter()
        .flatten()
        .map(|(j, lo, hi)| (j.min(lo), j.max(hi)))
        .collect()
}

/// For each item, whether its size must not change: a relative jump's
/// landing would move.
fn guarded(code: &Code, len: usize) -> Vec<bool> {
    let mut g = vec![false; len];
    for (lo, hi) in reach_spans(code) {
        // `hi` is the landing itself, whose size moves nothing.
        g[lo..hi.min(len)].fill(true);
    }
    g
}

/// A plain unconditional `jp` or `jr` to a label: its target.
fn plain_jump(item: &Item) -> Option<&crate::sm83::Expr> {
    match item {
        Item::Insn(i @ Insn { y: None, .. }) if matches!(i.op, Mnemonic::Jp | Mnemonic::Jr) => {
            i.jump_target()
        }
        _ => None,
    }
}

/// A conditional `jp` or `jr` to a label: its condition and target.
fn cond_jump(item: &Item) -> Option<(Cond, &crate::sm83::Expr)> {
    match item {
        Item::Insn(Insn {
            op: Mnemonic::Jp | Mnemonic::Jr,
            x: Some(Operand::Cond(c)),
            y: Some(Operand::Imm(e)),
        }) if !e.0.starts_with('@') => Some((*c, e)),
        _ => None,
    }
}

/// Emits no code and is no label.
fn quiet(item: &Item) -> bool {
    matches!(item, Item::Comment(_) | Item::Blank | Item::Assert(_))
}

fn label(item: &Item) -> bool {
    matches!(item, Item::Label { .. })
}
