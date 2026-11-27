//! Block layout. An `if` lowers to `jp cc, A` / `jp B`: the way to A
//! pays 4 M and the way to B 3 + 4. With A's code next, the pair is one
//! `jp !cc, B`, 3 M to A and 4 to B, and three bytes fewer.
//!
//! Where A's code is elsewhere, its run moves to just after the
//! conditional jump when that keeps every way in: nothing falls into the
//! run (the line before it ends in a jump or return), the run ends in
//! one, so nothing falls out of it, and the pair is not inside it. Where
//! `jp B` has a label of its own, something anywhere in the program may
//! jump there (whether anything does is not this section's text, so the
//! measuring and placed builds could disagree), so it stays, now after
//! A's run, which nothing falls out of. Labels move with their code and
//! every jump names a label, so each label keeps its ways in, and the
//! inverted jump reads the flag the pair read. A jump to the label that
//! follows it goes too.
//!
//! Not made: a move in a section with a line of unknown size (a `jr`'s
//! reach across it could not be checked) or a local label (its scope
//! would change), a move that puts some `jr` out of reach, any change of
//! size within an `@`-relative jump's reach, and a move that parts one
//! from its landing or lands inside its reach.

use super::{
    Offsets, build, cond_jump, guarded, in_reach, label, plain_jump, quiet, reach_spans, size,
};
use crate::sm83::{Code, Cond, Insn, Item, Mnemonic, Operand, ends_line};

pub(super) fn run(mut items: Vec<Item>) -> Vec<Item> {
    if items
        .iter()
        .any(|i| matches!(i, Item::Label { name, .. } if name.starts_with('.')))
    {
        return items;
    }
    let movable = items.iter().all(|i| size(i).is_some());
    let mut at = Section::of(&items);
    let mut i = 0;
    while i < items.len() {
        match step(&items, &at, i, movable) {
            Some(next) => {
                items = next;
                at = Section::of(&items);
            }
            None => i += 1,
        }
    }
    items
}

/// What a step reads of the section as it stands.
struct Section {
    code: Code,
    guard: Vec<bool>,
    spans: Vec<(usize, usize)>,
}

impl Section {
    fn of(items: &[Item]) -> Section {
        let code = build(items);
        Section {
            guard: guarded(&code, items.len()),
            spans: reach_spans(&code),
            code,
        }
    }
}

/// The section with the site at item `i` rewritten, if it is one that
/// may be.
fn step(items: &[Item], at: &Section, i: usize, movable: bool) -> Option<Vec<Item>> {
    let t = at.code.target(i)?;
    if at.guard[i] {
        return None;
    }
    let between = |a: usize, b: usize| (a..b).all(|j| quiet(&items[j]) || label(&items[j]));
    // A jump to the label that follows it.
    if t > i && between(i + 1, t) {
        let mut out = items.to_vec();
        out.remove(i);
        return Some(out);
    }
    let (cc, _) = cond_jump(&items[i])?;
    // `jp B`, at k, perhaps under labels from g.
    let g = (i + 1..items.len()).find(|&j| !quiet(&items[j]))?;
    let k = (g..items.len()).find(|&j| !quiet(&items[j]) && !label(&items[j]))?;
    let b = plain_jump(&items[k])?.clone();
    if at.guard[k] {
        return None;
    }
    let labeled = g < k;
    let inverted = Item::Insn(Insn::op2(
        Mnemonic::Jp,
        Operand::Cond(not(cc)),
        Operand::Imm(b),
    ));
    if !labeled && t > k && between(k + 1, t) {
        let mut out = items.to_vec();
        out[i] = inverted;
        out.remove(k);
        return Some(out);
    }
    if !movable {
        return None;
    }
    let (s, e) = run_of(items, t)?;
    if s <= k && i <= e {
        return None;
    }
    // The run goes in before `p`: in `jp B`'s place, or before its labels.
    let p = if labeled { g } else { k };
    for &(lo, hi) in &at.spans {
        let inside = s <= lo && hi <= e;
        let outside = hi < s || e < lo;
        if !(inside || outside) || (lo < p && p <= hi) {
            return None;
        }
    }
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    for (j, item) in items.iter().enumerate() {
        if (s..=e).contains(&j) {
            continue;
        }
        if j == p {
            out.extend(items[s..=e].iter().cloned());
        }
        if j == i {
            out.push(inverted.clone());
        } else if labeled || j != k {
            out.push(item.clone());
        }
    }
    jrs_in_reach(&out).then_some(out)
}

/// The run of code A's label `t` begins: from the first of the labels and
/// quiet lines just before it, which the line before them must not fall
/// into, to the first instruction that does not go on to the next.
fn run_of(items: &[Item], t: usize) -> Option<(usize, usize)> {
    let mut s = t;
    while s > 0 && (label(&items[s - 1]) || quiet(&items[s - 1])) {
        s -= 1;
    }
    let Item::Insn(before) = items.get(s.checked_sub(1)?)? else {
        return None;
    };
    if !ends_line(before) {
        return None;
    }
    let e = (t..items.len()).find(|&j| matches!(&items[j], Item::Insn(x) if ends_line(x)))?;
    Some((s, e))
}

/// Whether every `jr` to a label of the section still reaches it.
fn jrs_in_reach(items: &[Item]) -> bool {
    let code = build(items);
    let offsets = Offsets::of(items);
    (0..items.len()).all(|i| match (&items[i], code.target(i)) {
        (
            Item::Insn(Insn {
                op: Mnemonic::Jr, ..
            }),
            Some(t),
        ) => offsets.jr_offset(i, t, 2).is_some_and(in_reach),
        _ => true,
    })
}

fn not(c: Cond) -> Cond {
    match c {
        Cond::Nz => Cond::Z,
        Cond::Z => Cond::Nz,
        Cond::Nc => Cond::C,
        Cond::C => Cond::Nc,
    }
}
