//! The tracker's third rewrite (track.rs; leaf nWdjSb): `rarg`'s prologue
//! for a field through a pointer (code.rs ▸ `ind_hl`),
//!
//! ```text
//! ld hl, PTR / ld a, [hl+] / ld h, [hl] / add k / ld l, a   (and, where the
//! pointee may cross a page, jr nc, @+3 / inc h)
//! ```
//!
//! reads the pointer's two bytes again for every field, 14 M-cycles a field.
//! When the last prologue was for the same pointer and `HL`, and the
//! pointer's two bytes, have not changed since, `HL` is that prologue's
//! `HL` plus the difference of the two offsets: `inc l`/`dec l` (or
//! `ld a, l` / `add d` / `ld l, a`) where the pointee stays on one page,
//! `inc hl`/`dec hl` up to three where it may cross, else the prologue
//! stays. Like A1's shortcut it needs the flags its `add` sets dead, and
//! sets `A` (which the prologue leaves equal to `L`) only when it is read.
//!
//! What is known is dropped wherever track.rs drops its registers, and at
//! a store to either byte of the pointer. A store through `HL` leaves it:
//! a pointer's cell is a frame slot of the routine that reads it, which no
//! pointer the program passes can address.

use super::{Place, State, V};
use crate::flow::{self, Line};

/// `HL` as the last prologue left it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct At {
    ptr: u16,
    k: u16,
    /// Whether the pointee may cross a page (the prologue's form): None
    /// for an offset of 0, whose form says nothing.
    wide: Option<bool>,
    h: V,
    l: V,
}

impl At {
    /// The pointer's address.
    pub(super) fn ptr(&self) -> u16 {
        self.ptr
    }
}

/// A prologue at the head of the lines.
struct Prologue {
    ptr: u16,
    k: u16,
    wide: Option<bool>,
    len: usize,
}

fn parse(lines: &[&str]) -> Option<Prologue> {
    let [load, lo, hi, rest @ ..] = lines else {
        return None;
    };
    let ptr = load
        .strip_prefix("\tld hl, $")
        .filter(|h| h.len() == 4)
        .and_then(|h| u16::from_str_radix(h, 16).ok())?;
    if *lo != "\tld a, [hl+]" || *hi != "\tld h, [hl]" {
        return None;
    }
    match rest {
        ["\tld l, a", ..] => Some(Prologue {
            ptr,
            k: 0,
            wide: None,
            len: 4,
        }),
        [add, "\tld l, a", more @ ..] => {
            let k: u16 = add.strip_prefix("\tadd ")?.parse().ok()?;
            // A pointee past 255 bytes into a page adds the high byte too
            // (`ld a, h` / `adc`): not this prologue.
            if k > 0xFF || more.first() == Some(&"\tld a, h") {
                return None;
            }
            let wide = more.starts_with(&["\tjr nc, @+3", "\tinc h"]);
            Some(Prologue {
                ptr,
                k,
                wide: Some(wide),
                len: if wide { 7 } else { 5 },
            })
        }
        _ => None,
    }
}

/// The pointer of the prologue `lines` begin with, if they begin with one.
pub(super) fn prologue_ptr(lines: &[&str]) -> Option<u16> {
    parse(lines).map(|p| p.ptr)
}

impl State {
    /// A store to `p`: the pointer's bytes, if it is one of them, change.
    pub(super) fn ind_stored(&mut self, p: &Place) {
        if let (Some(at), Place::Abs(a)) = (self.ind, p)
            && (*a == at.ptr || *a == at.ptr + 1)
        {
            self.ind = None;
        }
    }

    /// The last prologue's `HL`, when nothing has changed it or the pointer.
    fn ind_here(&self, ptr: u16) -> Option<At> {
        self.ind
            .filter(|at| at.ptr == ptr && self.r[super::H] == at.h && self.r[super::L] == at.l)
    }
}

/// The instructions that move `HL` by `d` from one prologue's offset to
/// another's, when there are any; `wide` where the pointee may cross.
fn step_by(d: i32, wide: bool) -> Option<Vec<String>> {
    let n = d.unsigned_abs();
    let up = d > 0;
    if wide {
        let one = if up { "\tinc hl" } else { "\tdec hl" };
        return (n <= 3).then(|| vec![one.to_owned(); n as usize]);
    }
    Some(match n {
        0 => vec![],
        1..=3 => vec![if up { "\tinc l" } else { "\tdec l" }.to_owned(); n as usize],
        _ => vec![
            "\tld a, l".to_owned(),
            format!("\t{} {n}", if up { "add" } else { "sub" }),
            "\tld l, a".to_owned(),
        ],
    })
}

/// If the lines begin with a prologue, emits it (or what stands for it)
/// to `out`, updates what is known, and returns the lines it covered.
pub(super) fn rewrite(s: &mut State, lines: &[&str], out: &mut Vec<String>) -> Option<usize> {
    let p = parse(lines)?;
    let after = &lines[p.len..];
    let cur = s.ind_here(p.ptr);
    let steps = cur.and_then(|c| {
        if flow::live(after, false) {
            return None;
        }
        let wide = match (c.wide, p.wide) {
            (Some(true), Some(false)) | (Some(false), Some(true)) => return None,
            (Some(true), _) | (_, Some(true)) | (None, None) => true,
            _ => false,
        };
        let mut rep = step_by(i32::from(p.k) - i32::from(c.k), wide)?;
        if flow::live(after, true) && rep.last().is_none_or(|l| l != "\tld l, a") {
            rep.push("\tld a, l".to_owned());
        }
        Some(rep)
    });
    let wide = p.wide.or(cur.and_then(|c| c.wide));
    let emitted: Vec<String> = match steps {
        Some(rep) => rep,
        None => lines[..p.len].iter().map(|l| (*l).to_owned()).collect(),
    };
    for line in emitted {
        if let Line::Insn(op, args) = flow::parse(&line) {
            s.step(op, args);
        }
        out.push(line);
    }
    s.ind = Some(At {
        ptr: p.ptr,
        k: p.k,
        wide,
        h: s.r[super::H],
        l: s.r[super::L],
    });
    Some(p.len)
}
