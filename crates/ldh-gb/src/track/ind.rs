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
//! With Switches::hl_steps, a bare `inc hl` or `dec hl` moves what is
//! known by one (track.rs ▸ `step`), and the next prologue steps `HL`
//! from there by whole `inc hl`/`dec hl`s only, since the offset may then
//! lie outside the record a flat form promises stays on its page.
//!
//! What is known is dropped wherever track.rs drops its registers, and at
//! a store to either byte of the pointer. A store through `HL` leaves it:
//! a pointer's cell is a frame slot of the routine that reads it, which no
//! pointer the program passes can address.

use super::{Place, State, V};
use crate::sm83::{Ind, Insn, Item, Mnemonic, Operand, R8, R16};

/// `HL` as the last prologue left it: the pointee plus `k`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct At {
    ptr: u16,
    k: i32,
    /// Whether the pointee may cross a page (the prologue's form): None
    /// for an offset of 0, whose form says nothing.
    wide: Option<bool>,
    /// Moved by `inc hl` or `dec hl` since the prologue: `k` may lie past
    /// the record, where a step of `L` alone could miss a page's carry, so
    /// steps from here are whole 16-bit ones.
    moved: bool,
    h: V,
    l: V,
}

impl At {
    /// The pointer's address.
    pub(super) fn ptr(&self) -> u16 {
        self.ptr
    }

    /// The same pointer and offset, with `HL` now the values `h` and `l`.
    pub(super) fn at(self, h: V, l: V) -> At {
        At { h, l, ..self }
    }

    /// Whether `other` is the same pointer, offset and form, whatever
    /// numbers `HL` has in each.
    pub(super) fn same_place(&self, other: &At) -> bool {
        self.at(other.h, other.l) == *other
    }
}

/// A prologue at the head of the items.
struct Prologue {
    ptr: u16,
    k: i32,
    wide: Option<bool>,
    len: usize,
}

fn insn_of(item: &Item) -> Option<&Insn> {
    match item {
        Item::Insn(i) => Some(i),
        _ => None,
    }
}

fn is(item: &Item, want: Insn) -> bool {
    insn_of(item) == Some(&want)
}

fn ld_l_a() -> Insn {
    Insn::ld_r(R8::L, R8::A)
}

fn parse(items: &[Item]) -> Option<Prologue> {
    let [load, lo, hi, rest @ ..] = items else {
        return None;
    };
    let Some(Insn {
        op: Mnemonic::Ld,
        x: Some(Operand::R16(R16::Hl)),
        y: Some(Operand::Imm(at)),
    }) = insn_of(load)
    else {
        return None;
    };
    let ptr =
        at.0.strip_prefix('$')
            .filter(|h| h.len() == 4)
            .and_then(|h| u16::from_str_radix(h, 16).ok())?;
    let ld_a_hl_inc = Insn::op2(Mnemonic::Ld, Operand::R8(R8::A), Operand::Ind(Ind::HlInc));
    let ld_h_hl = Insn::op2(Mnemonic::Ld, Operand::R8(R8::H), Operand::Ind(Ind::Hl));
    if !is(lo, ld_a_hl_inc) || !is(hi, ld_h_hl) {
        return None;
    }
    match rest {
        [l, ..] if is(l, ld_l_a()) => Some(Prologue {
            ptr,
            k: 0,
            wide: None,
            len: 4,
        }),
        [add, l, more @ ..] if is(l, ld_l_a()) => {
            let Some(Insn {
                op: Mnemonic::Add,
                x: Some(Operand::Imm(k)),
                y: None,
            }) = insn_of(add)
            else {
                return None;
            };
            let k: i32 = k.0.parse().ok()?;
            // A pointee past 255 bytes into a page adds the high byte too
            // (`ld a, h` / `adc`): not this prologue.
            if !(0..=0xFF).contains(&k)
                || more
                    .first()
                    .is_some_and(|m| is(m, Insn::ld_r(R8::A, R8::H)))
            {
                return None;
            }
            let jr_nc = Insn::op2(
                Mnemonic::Jr,
                Operand::Cond(crate::sm83::Cond::Nc),
                Operand::Here(3),
            );
            let inc_h = Insn::op1(Mnemonic::Inc, Operand::R8(R8::H));
            let wide = matches!(more, [a, b, ..] if is(a, jr_nc) && is(b, inc_h));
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

/// The pointer of the prologue `items` begin with, if they begin with one.
pub(super) fn prologue_ptr(items: &[Item]) -> Option<u16> {
    parse(items).map(|p| p.ptr)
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
        self.ind.filter(|at| at.ptr == ptr && self.holds(at))
    }

    /// Whether `HL` is still what `at` says.
    pub(super) fn holds(&self, at: &At) -> bool {
        self.r[super::H] == at.h && self.r[super::L] == at.l
    }

    /// What `HL` points at after `inc hl` (`d` 1) or `dec hl` (-1), when
    /// the last prologue's `HL` is still in it (before the step's new
    /// numbers are minted).
    pub(super) fn ind_moved(&self, d: i32) -> Option<At> {
        let at = self.ind.filter(|at| self.holds(at))?;
        Some(At {
            k: at.k + d,
            moved: true,
            ..at
        })
    }
}

/// The instructions that move `HL` by `d` from one prologue's offset to
/// another's, when there are any; `wide` where the pointee may cross.
fn step_by(d: i32, wide: bool) -> Option<Vec<Insn>> {
    let n = d.unsigned_abs();
    let up = d > 0;
    if wide {
        let hl = Operand::R16(R16::Hl);
        let one = Insn::op1(if up { Mnemonic::Inc } else { Mnemonic::Dec }, hl);
        return (n <= 3).then(|| vec![one; n as usize]);
    }
    Some(match n {
        0 => vec![],
        1..=3 => {
            let l = Operand::R8(R8::L);
            let one = Insn::op1(if up { Mnemonic::Inc } else { Mnemonic::Dec }, l);
            vec![one; n as usize]
        }
        _ => vec![
            Insn::ld_r(R8::A, R8::L),
            Insn::alu_n(if up { Mnemonic::Add } else { Mnemonic::Sub }, n),
            ld_l_a(),
        ],
    })
}

/// If the items begin with a prologue, emits it (or what stands for it)
/// to `out`, updates what is known, and returns the items it covered.
/// `may_change(n)` says whether the first `n` items may be replaced, and
/// `live(n, a)` whether `A` (`a`) or the flags are live before item `n`.
pub(super) fn rewrite(
    s: &mut State,
    items: &[Item],
    out: &mut Vec<Item>,
    may_change: impl Fn(usize) -> bool,
    live: impl Fn(usize, bool) -> bool,
) -> Option<usize> {
    let Some(p) = parse(items) else {
        // walk.rs offers every instruction here first, so the rewrite
        // that needs only what is known of `A` is made here too.
        return super::holds::a_holds(s, items, may_change, live);
    };
    let after = p.len;
    let cur = s.ind_here(p.ptr);
    let steps = cur.filter(|_| may_change(p.len)).and_then(|c| {
        if live(after, false) {
            return None;
        }
        let wide = match (c.wide, p.wide) {
            (Some(true), Some(false)) | (Some(false), Some(true)) => return None,
            _ if c.moved => true,
            (Some(true), _) | (_, Some(true)) | (None, None) => true,
            _ => false,
        };
        let mut rep = step_by(p.k - c.k, wide)?;
        if live(after, true) && rep.last().is_none_or(|l| *l != ld_l_a()) {
            rep.push(Insn::ld_r(R8::A, R8::L));
        }
        Some(rep)
    });
    let wide = p.wide.or(cur.and_then(|c| c.wide));
    let emitted: Vec<Item> = match steps {
        Some(rep) => rep.into_iter().map(Item::Insn).collect(),
        None => items[..p.len].to_vec(),
    };
    for item in emitted {
        if let Item::Insn(insn) = &item {
            s.step(insn);
        }
        out.push(item);
    }
    s.ind = Some(At {
        ptr: p.ptr,
        k: p.k,
        wide,
        moved: false,
        h: s.r[super::H],
        l: s.r[super::L],
    });
    Some(p.len)
}
