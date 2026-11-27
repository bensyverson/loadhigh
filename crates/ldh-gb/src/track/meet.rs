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
use std::collections::{HashMap, HashSet};

use super::{Place, State};
use crate::flow::{self, Args, Line};

/// What the scan of a section knows about a label.
#[derive(Clone, Debug, Default)]
pub(super) struct Join {
    /// Every way in is seen: forward jumps in the section and the line
    /// before.
    pub visible: bool,
    /// Named by a jump on a later line.
    pub back: bool,
    /// Named other than as a `jr`/`jp` target in the section, here or
    /// elsewhere.
    pub named: bool,
    /// Within reach of an `@`-relative jump.
    pub tainted: bool,
    /// Not a plain label: local (`.x`), exported (`x::`) or a directive.
    pub odd: bool,
}

/// The label a `jr`/`jp`, conditional or not, names.
pub(super) fn jump_target<'a>(op: &str, args: flow::Args<'a>) -> Option<&'a str> {
    if !matches!(op, "jr" | "jp") {
        return None;
    }
    let to = match args {
        (Some(to), None) => to,
        (Some(_), Some(to)) => to,
        _ => return None,
    };
    (!to.starts_with('@') && to != "hl").then_some(to)
}

/// The `@` offset of a relative jump: `jr nc, @+3` is 3, `jr @` 0.
fn relative(op: &str, args: flow::Args<'_>) -> Option<i64> {
    if !matches!(op, "jr" | "jp") {
        return None;
    }
    let to = match args {
        (Some(to), None) | (Some(_), Some(to)) => to,
        _ => return None,
    };
    let rest = to.strip_prefix('@')?.replace(' ', "");
    if rest.is_empty() {
        return Some(0);
    }
    rest.parse().ok()
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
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

/// The labels of one section and how each may be reached. `all` counts
/// each word's uses in all the text that may name one: this section's,
/// and every other the program has.
pub(super) fn scan(lines: &[&str], all: &HashMap<&str, usize>) -> HashMap<String, Join> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut joins: HashMap<String, Join> = HashMap::new();
    let mut insns: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        match flow::parse(line) {
            Line::Label(name) => {
                let raw = line.trim();
                let odd = !plain(name) || raw.ends_with("::");
                at.insert(name.to_owned(), i);
                joins.insert(
                    name.to_owned(),
                    Join {
                        odd,
                        ..Join::default()
                    },
                );
            }
            Line::Insn(..) => insns.push(i),
            Line::Quiet => {}
        }
    }
    // Uses as a jump target, and any other use in the section.
    let mut jumps: HashMap<&str, usize> = HashMap::new();
    let mut tainted: HashSet<usize> = HashSet::new();
    for (k, &i) in insns.iter().enumerate() {
        let Line::Insn(op, args) = flow::parse(lines[i]) else {
            continue;
        };
        if let Some(to) = jump_target(op, args)
            && let Some(&l) = at.get(to)
        {
            *jumps.entry(to).or_insert(0) += 1;
            if l < i
                && let Some(j) = joins.get_mut(to)
            {
                j.back = true;
            }
        }
        if let Some(d) = relative(op, args) {
            // Every instruction is at least a byte and the jump itself two,
            // so `@+n` lands within the next n instructions and `@-n` within
            // the n before (and on the jump itself): every label among
            // those lines may be where it lands.
            let n = d.unsigned_abs() as usize;
            let (lo, hi) = if d > 0 {
                (i + 1, insns.get(k + n).copied().unwrap_or(lines.len()))
            } else {
                // `jr @` lands on itself, so on a label just before it.
                let before = k.checked_sub(n + 1).map_or(0, |b| insns[b] + 1);
                (before, i)
            };
            tainted.extend(lo..hi.min(lines.len()));
        }
    }
    for (name, j) in &mut joins {
        // Its own line, its jumps, and nothing else anywhere.
        let uses = all.get(name.as_str()).copied().unwrap_or(0);
        let as_jump = jumps.get(name.as_str()).copied().unwrap_or(0);
        j.named = uses > 1 + as_jump;
        j.tainted = tainted.contains(&at[name]);
        j.visible = !(j.back || j.named || j.tainted || j.odd);
    }
    joins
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

/// The pointer of the first prologue in the block `lines` begin, before
/// the next label.
pub(super) fn head_ptr(lines: &[&str]) -> Option<u16> {
    let end = lines
        .iter()
        .position(|l| matches!(flow::parse(l), Line::Label(_)))
        .unwrap_or(lines.len());
    (0..end).find_map(|i| super::ind::prologue_ptr(&lines[i..end]))
}

/// Whether control never goes on to the next line: a jump or return with
/// no condition.
pub(super) fn ends_line(op: &str, args: Args<'_>) -> bool {
    matches!(
        (op, args),
        ("jp" | "jr", (Some(_), None)) | ("ret", (None, None)) | ("reti", _)
    )
}

/// The census's row for the label on line `i`.
pub(super) fn census_row(
    lines: &[&str],
    i: usize,
    name: &str,
    join: &Join,
    fall: bool,
    preds: &[State],
    met: Option<&State>,
) -> Row {
    let section = lines[0].split('"').nth(1).unwrap_or("").to_owned();
    let head_ptr = head_ptr(&lines[i + 1..]);
    let (regs, consts, bytes, ind) = match met {
        Some(m) => {
            let agreed: Vec<usize> = (0..super::REGS.len())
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
