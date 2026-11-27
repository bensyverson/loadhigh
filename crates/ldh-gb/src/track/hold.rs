//! The tracker's rewrites through a pointer held in `DE` (Switches::
//! hold_de; step 4.6a, leaf apJsSU). region.rs plants `push de` /
//! `ld d, h` / `ld e, l` after a pointer's prologue; `ld e, l` there, with
//! `ind` holding `HL` (track.rs ▸ `ld`), makes `DE` hold the same pointer
//! at the same offset, with the same form and reach. While it holds and
//! `HL` does not hold that pointer, a prologue for it is one of:
//!
//! - with a load of `A` (`ld a, [hl]`) or a store of `B` or `C`
//!   (`ld [hl], c`) after it, `DE` stepped to the prologue's offset and
//!   `ld a, [de]`, or `ld a, c` / `ld [de], a`, where `HL`, the flags and
//!   (for a store) `A` are dead after, and `D` and `E` too when `DE`
//!   moves, since the text after reads them as they were. `HL` keeps the
//!   other pointer, so its next prologue is ind.rs's step;
//! - else an A1 from `DE`: `ld h, d` / `ld a, e` / `add k` / `ld l, a`
//!   (`ld h, d` / `ld l, e` for offset 0), with the prologue's carry pair
//!   where it has one. Where `DE` is at the pointer's first byte this is
//!   the prologue's own arithmetic, `A` and the flags included; where it
//!   has moved, `ld h, d` / `ld l, e` and ind.rs's step from there, with
//!   the flags dead, where that saves at least 4 M.
//!
//! `DE` steps as ind.rs steps `HL`: `E` alone where the flat form promises
//! the pointee stays on its page from where `DE` is to the target, else
//! all sixteen bits. The fact goes wherever `D` or `E` changes otherwise,
//! at a store to the pointer's cell (ind.rs ▸ `ind_stored`), and at a meet
//! unless every way in holds it at one offset (meet.rs).

use super::ind::{self, At, Prologue, follow, jr_nc_skip, ld_l_a};
use super::{A, D, E, H, L, State};
use crate::sm83::{Effects, Ind, Insn, Item, Mnemonic, Operand, R8, R16, RegSet};

fn de_regs() -> RegSet {
    RegSet::of(R8::D).union(RegSet::of(R8::E))
}

fn hl_regs() -> RegSet {
    RegSet::of(R8::H).union(RegSet::of(R8::L))
}

impl State {
    /// `DE` copied from `HL` (`ld d, h` / `ld e, l`): it holds what `HL`'s
    /// pointer fact says, if one holds.
    pub(super) fn de_from_hl(&mut self) {
        self.de = self
            .ind
            .filter(|at| self.holds(at) && self.r[D] == self.r[H] && self.r[E] == self.r[L])
            .map(|at| at.at(self.r[D], self.r[E]));
    }

    /// Whether `DE` is still what `at` says.
    pub(super) fn holds_de(&self, at: &At) -> bool {
        self.r[D] == at.h && self.r[E] == at.l
    }

    /// What `DE` holds of the pointer in `ptr`, when it still does.
    fn de_here(&self, ptr: u16) -> Option<At> {
        self.de.filter(|at| at.ptr == ptr && self.holds_de(at))
    }
}

/// What moves `DE` from `c`'s offset to `p`'s: the cheapest of ind.rs's
/// forms, on `D` and `E`.
fn de_step(c: &At, p: &Prologue) -> Option<Vec<Insn>> {
    let wide = match (c.wide, p.wide) {
        (Some(a), Some(b)) if a != b => return None,
        (a, b) => a.or(b),
    };
    let d = p.k - c.k;
    let n = d.unsigned_abs();
    let up = d > 0;
    let on_page = wide == Some(false) && !c.moved && (0..=c.reach.max(p.k)).contains(&c.k);
    let step = |r: Operand| Insn::op1(if up { Mnemonic::Inc } else { Mnemonic::Dec }, r);
    if n == 0 {
        return Some(Vec::new());
    }
    if n <= 3 {
        let one = if on_page {
            step(Operand::R8(R8::E))
        } else {
            step(Operand::R16(R16::De))
        };
        return Some(vec![one; n as usize]);
    }
    if n > 0xFF {
        return None;
    }
    let mut rep = vec![
        Insn::ld_r(R8::A, R8::E),
        Insn::alu_n(if up { Mnemonic::Add } else { Mnemonic::Sub }, n),
        Insn::ld_r(R8::E, R8::A),
    ];
    if !on_page {
        rep.push(jr_nc_skip());
        rep.push(step(Operand::R8(R8::D)));
    }
    Some(rep)
}

/// A byte the prologue's `HL` is used for once: a load of `A`, or a store
/// of `B` or `C`.
enum Access {
    Load,
    Store(R8),
}

fn access(item: Option<&Item>) -> Option<Access> {
    let Some(Item::Insn(insn)) = item else {
        return None;
    };
    match (insn.op, insn.x.as_ref(), insn.y.as_ref()) {
        (Mnemonic::Ld, Some(Operand::R8(R8::A)), Some(Operand::Ind(Ind::Hl))) => Some(Access::Load),
        (Mnemonic::Ld, Some(Operand::Ind(Ind::Hl)), Some(Operand::R8(r @ (R8::B | R8::C)))) => {
            Some(Access::Store(*r))
        }
        _ => None,
    }
}

/// If the items begin with a prologue for the pointer `DE` holds, emits
/// what stands for it (and the access after it, when that goes through
/// `DE`) to `out`, updates what is known, and returns the items it
/// covered. `may_change`, `live` as ind.rs's `rewrite`; `dead(n, regs)`
/// whether `regs` are read before they are written on every way on from
/// item `n`.
pub(super) fn rewrite(
    s: &mut State,
    items: &[Item],
    out: &mut Vec<Item>,
    may_change: impl Fn(usize) -> bool,
    live: impl Fn(usize, bool) -> bool,
    dead: impl Fn(usize, RegSet) -> bool,
) -> Option<usize> {
    let p = ind::parse(items)?;
    let de = s.de_here(p.ptr)?;
    if s.ind.is_some_and(|at| at.ptr == p.ptr && s.holds(&at)) {
        // `HL` already holds it: ind.rs steps it there.
        return None;
    }
    if let Some(n) = through_de(s, items, &p, &de, out, &may_change, &live, &dead) {
        return Some(n);
    }
    a1_from_de(s, items, &p, &de, out, &may_change, &live)
}

/// What `insns` cost in M-cycles, a branch's way past it taken.
fn cost<'a>(insns: impl IntoIterator<Item = &'a Insn>) -> u32 {
    insns
        .into_iter()
        .map(|i| Effects::of(i).map_or(u32::from(u8::MAX), |e| u32::from(e.cost.not_taken)))
        .sum()
}

/// What an A1 from a `DE` that has moved must save against the prologue
/// it stands for, so that region.rs and sweep.rs may count about 5 M for
/// one.
const MOVED_A1_SAVES: u32 = 4;

#[allow(clippy::too_many_arguments)]
fn through_de(
    s: &mut State,
    items: &[Item],
    p: &Prologue,
    de: &At,
    out: &mut Vec<Item>,
    may_change: &impl Fn(usize) -> bool,
    live: &impl Fn(usize, bool) -> bool,
    dead: &impl Fn(usize, RegSet) -> bool,
) -> Option<usize> {
    let access = access(items.get(p.len))?;
    let after = p.len + 1;
    if !may_change(after) || live(after, false) || !dead(after, hl_regs()) {
        return None;
    }
    if matches!(access, Access::Store(_)) && live(after, true) {
        return None;
    }
    let mut rep = de_step(de, p)?;
    if !rep.is_empty() && !dead(after, de_regs()) {
        return None;
    }
    let de_byte = Operand::Ind(Ind::De);
    match access {
        Access::Load => rep.push(Insn::op2(Mnemonic::Ld, Operand::R8(R8::A), de_byte)),
        Access::Store(r) => {
            // `ld c, a` before the prologue often left `A` the value.
            let keeps_a = rep.iter().all(|i| i.x != Some(Operand::R8(R8::A)));
            if !(keeps_a && s.r[A] == s.r[r as usize]) {
                rep.push(Insn::ld_r(R8::A, r));
            }
            rep.push(Insn::op2(Mnemonic::Ld, de_byte, Operand::R8(R8::A)));
        }
    }
    follow(s, &rep);
    s.de = Some(At {
        k: p.k,
        wide: de.wide.or(p.wide),
        reach: de.reach.max(p.k),
        h: s.r[D],
        l: s.r[E],
        ..*de
    });
    out.extend(rep.into_iter().map(Item::Insn));
    Some(after)
}

fn a1_from_de(
    s: &mut State,
    items: &[Item],
    p: &Prologue,
    de: &At,
    out: &mut Vec<Item>,
    may_change: &impl Fn(usize) -> bool,
    live: &impl Fn(usize, bool) -> bool,
) -> Option<usize> {
    if !may_change(p.len) {
        return None;
    }
    let after = p.len;
    let mut rep = vec![Insn::ld_r(R8::H, R8::D)];
    if de.k == 0 && p.k == 0 {
        rep.push(Insn::ld_r(R8::L, R8::E));
        if live(after, true) {
            rep.push(Insn::ld_r(R8::A, R8::L));
        }
    } else if de.k == 0 {
        // The prologue's own arithmetic on the bytes `DE` holds.
        rep.push(Insn::ld_r(R8::A, R8::E));
        rep.push(Insn::alu_n(Mnemonic::Add, p.k));
        rep.push(ld_l_a());
        if p.wide == Some(true) {
            rep.push(jr_nc_skip());
            rep.push(Insn::op1(Mnemonic::Inc, Operand::R8(R8::H)));
        }
    } else {
        if !s.reoffset || live(after, false) {
            return None;
        }
        rep.push(Insn::ld_r(R8::L, R8::E));
        let step = ind::reoffset(de, p)?;
        let sets_l = step.contains(&ld_l_a());
        rep.extend(step);
        if live(after, true) && !sets_l {
            rep.push(Insn::ld_r(R8::A, R8::L));
        }
        let was = cost(items[..p.len].iter().filter_map(|i| match i {
            Item::Insn(i) => Some(i),
            _ => None,
        }));
        if cost(&rep) + MOVED_A1_SAVES > was {
            return None;
        }
    }
    follow(s, &rep);
    let wide = p.wide.or(de.wide);
    let reach = de.reach.max(p.k);
    s.ind = Some(At {
        ptr: p.ptr,
        k: p.k,
        wide,
        moved: false,
        reach: if s.reoffset { reach } else { 0 },
        h: s.r[H],
        l: s.r[L],
    });
    s.de = Some(At { wide, reach, ..*de });
    out.extend(rep.into_iter().map(Item::Insn));
    Some(p.len)
}
