//! Where branches meet (leaf Im7MIu; project/2026-11-27-pass-design-
//! provocations.md ▸ The experiment): a label whose every predecessor is
//! visible and earlier in its section starts from what all of them agree
//! on, instead of from nothing.
//!
//! A predecessor is visible when it is the line before (an instruction
//! that may fall through) or a `jr`/`jp`, conditional or not, naming the
//! label from inside its section. The label forgets as before when it is
//! also reached any other way, or may be: named anywhere else in the
//! program's text (a call, a table, a `LOW`/`HIGH` resume address, another
//! section, so a `jp hl` or the runtime), named by a later jump (a back
//! edge), a local or exported label, a column-0 line that is no plain
//! label, or within reach of an `@`-relative jump, which lands without a
//! label to name it.
//!
//! A fact relates a register, a byte or `HL`'s pointer to a constant or to
//! another fact of the same state through a value number, so a meet that
//! keeps only the facts every predecessor holds identically is sound
//! whatever a number stood for on each path, and a number it mints is past
//! every number the section has used. What it loses: numbers minted after
//! the branch differ between paths, so a byte each path loaded alike is
//! not known at the join. In practice what survives is constants, D and E
//! (the owner's record), and what was known before the branch.

use std::cell::RefCell;
use std::collections::HashMap;

use super::{Place, State};
use crate::sm83::{Entry, Item, Kind, Operand, kind};

/// Whether a jump's target is `@`-relative: it lands inside the straight
/// line, with no label to name it.
pub(super) fn relative_target(t: &Operand) -> bool {
    match t {
        Operand::Here(_) => true,
        Operand::Imm(e) => e.0.starts_with('@'),
        _ => false,
    }
}

/// Every identifier-like word in `text`, counted.
pub(super) fn words(text: &str) -> HashMap<&str, usize> {
    let mut n = HashMap::new();
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if !w.is_empty() {
            *n.entry(w).or_insert(0) += 1;
        }
    }
    n
}

impl State {
    /// What every one of `preds` agrees on, numbering on from `next`.
    pub(super) fn meet(preds: &[State], next: u32) -> State {
        let mut s = preds[0].clone();
        s.next = next;
        for p in &preds[1..] {
            for r in 0..s.r.len() {
                if s.r[r] != p.r[r] {
                    s.r[r] = s.fresh();
                }
            }
            s.mem.retain(|(q, v)| p.known(q) == Some(*v));
            if s.base != p.base {
                s.mem.retain(|(q, _)| !matches!(q, Place::Rec(_)));
                s.base = s.fresh();
            }
            if s.ind != p.ind {
                s.ind = None;
            }
        }
        // A pointer whose `HL` the meet lost is dropped where it is read
        // (ind.rs ▸ `ind_here` checks `HL`).
        s
    }
}

/// One label's row in the census: how it may be reached and, where every
/// way in is seen, what its predecessors agree on.
#[derive(Clone, Debug)]
pub struct Row {
    /// The section's name, as its `SECTION` line quotes it.
    pub section: String,
    pub label: String,
    /// Whether the line before may fall into it.
    pub fall: bool,
    /// Jumps naming it from inside the section.
    pub jumps: usize,
    pub back: bool,
    /// Named other than as a jump target in its section, anywhere in the
    /// text the tracker was given.
    pub named: bool,
    pub tainted: bool,
    pub odd: bool,
    /// Registers every predecessor agrees on, and of those constants.
    pub regs: usize,
    pub consts: usize,
    /// Remembered bytes every predecessor agrees on, and the fewest any
    /// one predecessor remembered.
    pub bytes: usize,
    pub fewest_bytes: usize,
    /// Predecessors holding a pointer prologue's `HL` (ind.rs), and
    /// whether one survives the meet.
    pub ind_preds: usize,
    pub ind: bool,
    /// The pointer of the block's first prologue, if it has one, and
    /// whether the surviving `HL` is that pointer's.
    pub head_ptr: Option<u16>,
    pub head_hit: bool,
}

thread_local! {
    static CENSUS: RefCell<Option<(bool, Vec<Row>)>> = const { RefCell::new(None) };
}

/// Runs `f` with the tracker's meet on or off, collecting a census row for
/// every label the tracker passes on this thread.
pub fn census<R>(meet: bool, f: impl FnOnce() -> R) -> (R, Vec<Row>) {
    CENSUS.with(|c| *c.borrow_mut() = Some((meet, Vec::new())));
    let r = f();
    let rows = CENSUS.with(|c| c.borrow_mut().take().map(|(_, r)| r).unwrap_or_default());
    (r, rows)
}

/// The meet the census asked for, if one is running on this thread.
pub(super) fn census_meet() -> Option<bool> {
    CENSUS.with(|c| c.borrow().as_ref().map(|(m, _)| *m))
}

pub(super) fn record(row: Row) {
    CENSUS.with(|c| {
        if let Some((_, rows)) = c.borrow_mut().as_mut() {
            rows.push(row);
        }
    });
}

/// The pointer of the first prologue in the block `items` begin, before
/// the next label.
pub(super) fn head_ptr(items: &[Item]) -> Option<u16> {
    let end = items
        .iter()
        .position(|l| matches!(kind(l), Kind::Label(_)))
        .unwrap_or(items.len());
    (0..end).find_map(|i| super::ind::prologue_ptr(&items[i..end]))
}

/// The census's row for the label on line `i`.
pub(super) fn census_row(
    lines: &[Item],
    i: usize,
    name: &str,
    join: &Entry,
    fall: bool,
    preds: &[State],
    met: Option<&State>,
) -> Row {
    let section = lines[0]
        .to_string()
        .split('"')
        .nth(1)
        .unwrap_or("")
        .to_owned();
    let head_ptr = head_ptr(&lines[i + 1..]);
    let (regs, consts, bytes, ind) = match met {
        Some(m) => {
            let agreed: Vec<usize> = (0..crate::sm83::R8::ALL.len())
                .filter(|r| preds.iter().all(|p| p.r[*r] == preds[0].r[*r]))
                .collect();
            let consts = agreed
                .iter()
                .filter(|r| matches!(m.r[**r], super::V::Const(_)))
                .count();
            (agreed.len(), consts, m.mem.len(), m.ind)
        }
        None => (0, 0, 0, None),
    };
    Row {
        section,
        label: name.to_owned(),
        fall,
        jumps: preds.len() - usize::from(fall),
        back: join.back,
        named: join.named,
        tainted: join.tainted,
        odd: join.odd,
        regs,
        consts,
        bytes,
        fewest_bytes: preds.iter().map(|p| p.mem.len()).min().unwrap_or(0),
        ind_preds: preds.iter().filter(|p| p.ind.is_some()).count(),
        ind: ind.is_some(),
        head_ptr,
        head_hit: ind.is_some_and(|at| Some(at.ptr()) == head_ptr),
    }
}
