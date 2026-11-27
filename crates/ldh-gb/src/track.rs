//! Register-content tracking between pattern rows (rulings ▸
//! Ninety-second round 9; project/2026-11-15-gb-optimizations-research.md,
//! item 2; patterns.md Errata 71). Each row loads its operands as if
//! nothing were known, so along a straight line of the scripts' and
//! routines' code this follows what each register and some memory bytes
//! hold, as value numbers, and rewrites three things:
//!
//! - an A1 prologue (`ld h, d` / `ld a, e` / `add k` / `ld l, a`) when `H`
//!   already holds `D` and `L` holds `E` plus some `j`: `L` is stepped by
//!   `inc l`, `dec l` or `ld a, l` / `add k - j` / `ld l, a`, or left, and
//!   `A` set only when it is read before it is overwritten; only when the
//!   flags A1's `add` sets are overwritten before anything reads them;
//! - a load of `A` from a byte it, or another register, already holds;
//! - a store of a register to a byte that already holds its value.
//!
//! What is known is forgotten after every call, restart and unconditional
//! jump, at any instruction this does not model, and at every label a jump
//! may reach from somewhere unseen; a label whose every way in is seen
//! (the line before, forward jumps in its section) starts from what they
//! agree on (track/meet.rs). Only plain bytes are remembered: work
//! RAM at a constant address, the temporaries and hWide, and the owner's
//! record through `H` equal to `D` as it was at the last label (DE is
//! always the base of an owner's record in work RAM, patterns.md §1); no
//! interrupt handler writes any of them. A store to one forgets every
//! remembered byte it may share an address with; a store to any other
//! byte, or through an unknown pointer, forgets them all.
//!
//! It reads the typed instructions and blocks of sm83, not their text.

use std::collections::HashMap;

use crate::sm83::{
    Code, Ind, Insn, Item, Kind, Mnemonic, Operand, Plain, R8, R16, ends_line, kind, live,
    parse_text, print_text,
};

mod ind;
mod meet;

pub use meet::{Row as CensusRow, census};

/// Whether labels meet (meet.rs) when no census says otherwise.
const MEET: bool = true;

/// Runs the tracker over the scripts' and routines' sections of `code`,
/// leaving every other section as it is.
pub fn run(code: &str) -> String {
    run_in(code, &[])
}

/// [`run`], where `others` is the rest of the program's text: a label
/// named there is reached from there, so no meet starts it.
pub fn run_in(code: &str, others: &[&str]) -> String {
    let meet = meet::census_meet().unwrap_or(MEET);
    let mut all = meet::words(code);
    for text in others {
        for (w, n) in meet::words(text) {
            *all.entry(w).or_insert(0) += n;
        }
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
        let section = &items[start..i];
        match &section[0] {
            Item::Section(header) if header.ends_with(crate::rom0::BANK1) => {
                out.extend(rewrite(section, &all, meet));
            }
            _ => out.extend(section.iter().cloned()),
        }
    }
    print_text(&out, newline)
}

/// A value: a constant, an unknown, or an unknown plus a constant (mod
/// 256), which is how A1 builds `L` from `E`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum V {
    Const(u8),
    Plus(u32, u8),
}

impl V {
    fn plus(self, k: u8) -> V {
        match self {
            V::Const(c) => V::Const(c.wrapping_add(k)),
            V::Plus(n, j) => V::Plus(n, j.wrapping_add(k)),
        }
    }

    /// `k` with `self` = `other` + `k`, when both are offsets of one base.
    fn minus(self, other: V) -> Option<u8> {
        match (self, other) {
            (V::Const(a), V::Const(b)) => Some(a.wrapping_sub(b)),
            (V::Plus(n, a), V::Plus(m, b)) if n == m => Some(a.wrapping_sub(b)),
            _ => None,
        }
    }
}

/// A plain byte whose contents may be remembered.
#[derive(Clone, PartialEq, Debug)]
enum Place {
    /// Work RAM at a constant address.
    Abs(u16),
    /// A temporary or hWide byte, by its name as written.
    Hram(String),
    /// The byte at `D`'s value at the last label, low byte this value.
    Rec(V),
}

impl Place {
    /// Whether a store to `self` may change `other`.
    fn may_alias(&self, other: &Place) -> bool {
        match (self, other) {
            (Place::Abs(a), Place::Abs(b)) => a == b,
            (Place::Hram(a), Place::Hram(b)) => a == b,
            (Place::Rec(a), Place::Rec(b)) => a.minus(*b).is_none_or(|d| d == 0),
            (Place::Abs(_), Place::Rec(_)) | (Place::Rec(_), Place::Abs(_)) => true,
            _ => false,
        }
    }
}

const A: usize = 0;
const D: usize = 3;
const E: usize = 4;
const H: usize = 5;
const L: usize = 6;

/// The register an operand names, as an index of `R8::ALL`.
fn reg(o: &Operand) -> Option<usize> {
    match o {
        Operand::R8(r) => Some(*r as usize),
        _ => None,
    }
}

/// The value of a number operand.
fn number(o: &Operand) -> Option<i64> {
    match o {
        Operand::Imm(e) => e.literal(),
        _ => None,
    }
}

/// Whether the operand is a byte in memory, written in brackets.
fn bracket(o: &Operand) -> bool {
    matches!(o, Operand::Ind(_) | Operand::Mem(_))
}

const HL_BYTE: Operand = Operand::Ind(Ind::Hl);

/// `[hl+]` and `[hl-]`: the byte `[hl]` names, with `HL` stepped after.
fn post(o: &Operand) -> Option<&'static Operand> {
    matches!(o, Operand::Ind(Ind::HlInc | Ind::HlDec)).then_some(&HL_BYTE)
}

#[derive(Clone)]
struct State {
    r: [V; 7],
    /// `D` at the last label.
    base: V,
    mem: Vec<(Place, V)>,
    next: u32,
    /// What `HL` holds, when the last `rarg` prologue set it (ind.rs).
    ind: Option<ind::At>,
}

impl State {
    fn new() -> State {
        let mut s = State {
            r: [V::Const(0); 7],
            base: V::Const(0),
            mem: Vec::new(),
            next: 0,
            ind: None,
        };
        s.reset();
        s
    }

    fn fresh(&mut self) -> V {
        self.next += 1;
        V::Plus(self.next, 0)
    }

    /// Nothing known.
    fn reset(&mut self) {
        for i in 0..R8::ALL.len() {
            self.r[i] = self.fresh();
        }
        self.base = self.r[D];
        self.mem.clear();
        self.ind = None;
    }

    /// The plain byte an operand like `[hl]` or `[$C123]` names.
    fn place(&self, operand: &Operand) -> Option<Place> {
        match operand {
            Operand::Ind(Ind::Hl) => {
                if let (V::Const(h), V::Const(l)) = (self.r[H], self.r[L]) {
                    let a = u16::from(h) << 8 | u16::from(l);
                    return (0xC000..0xE000).contains(&a).then_some(Place::Abs(a));
                }
                (self.r[H] == self.base).then_some(Place::Rec(self.r[L]))
            }
            Operand::Mem(e) => match e.plain()? {
                Plain::Hram(name) => Some(Place::Hram(name.to_owned())),
                Plain::Abs(a) => Some(Place::Abs(a)),
            },
            _ => None,
        }
    }

    fn known(&self, p: &Place) -> Option<V> {
        self.mem.iter().find(|(q, _)| q == p).map(|(_, v)| *v)
    }

    /// A store of `v` to the byte `operand` names: every remembered byte
    /// it may share forgotten, then it remembered if plain.
    fn store(&mut self, operand: &Operand, v: Option<V>) {
        match self.place(operand) {
            Some(p) => {
                self.ind_stored(&p);
                self.mem.retain(|(q, _)| !p.may_alias(q));
                let v = v.unwrap_or_else(|| self.fresh());
                self.mem.push((p, v));
            }
            None => self.mem.clear(),
        }
    }

    /// A load of the byte `operand` names into register `r`.
    fn load(&mut self, r: usize, operand: &Operand) {
        let v = match self.place(operand) {
            Some(p) => match self.known(&p) {
                Some(v) => v,
                None => {
                    let v = self.fresh();
                    self.mem.push((p, v));
                    v
                }
            },
            None => self.fresh(),
        };
        self.r[r] = v;
    }

    /// The value of a source operand: a register or a constant.
    fn value(&mut self, s: &Operand) -> V {
        match (reg(s), number(s)) {
            (Some(r), _) => self.r[r],
            (None, Some(n)) => V::Const(n as u8),
            _ => self.fresh(),
        }
    }

    /// Both halves of a register pair forgotten (`af` forgets `A`).
    fn forget_pair(&mut self, rr: &Operand) {
        let halves: &[R8] = match rr {
            Operand::R16(R16::Bc) => &[R8::B, R8::C],
            Operand::R16(R16::De) => &[R8::D, R8::E],
            Operand::R16(R16::Hl) => &[R8::H, R8::L],
            Operand::R16(R16::Af) => &[R8::A],
            Operand::R16(R16::Sp) => &[],
            // Not a register pair: nothing about it is known.
            _ => return self.reset(),
        };
        for r in halves {
            self.r[*r as usize] = self.fresh();
        }
    }

    /// What one instruction does to what is known.
    fn step(&mut self, insn: &Insn) {
        use Mnemonic::*;
        let (x, y) = (insn.x.as_ref(), insn.y.as_ref());
        match (insn.op, x, y) {
            (Ld | Ldh, Some(d), Some(s)) => self.ld(d, s),
            (Add | Sub | And | Or | Xor | Cp | Adc | Sbc, Some(x), None) => {
                let a = self.r[A];
                let is_a = matches!(x, Operand::R8(R8::A));
                self.r[A] = match (insn.op, number(x)) {
                    (Cp, _) => a,
                    (And | Or, _) if is_a => a,
                    (Xor | Sub, _) if is_a => V::Const(0),
                    (Add, Some(k)) => a.plus(k as u8),
                    (Sub, Some(k)) => a.plus((k as u8).wrapping_neg()),
                    _ => self.fresh(),
                };
            }
            (Inc | Dec, Some(x), None) => {
                let k = if insn.op == Inc { 1 } else { 255 };
                match x {
                    Operand::R8(r) => self.r[*r as usize] = self.r[*r as usize].plus(k),
                    Operand::Ind(Ind::Hl) => self.store(x, None),
                    Operand::R16(R16::Sp) => {}
                    _ => self.forget_pair(x),
                }
            }
            (Rl | Rr | Rlc | Rrc | Sla | Sra | Srl | Swap, Some(x), None)
            | (Set | Res, Some(_), Some(x)) => match reg(x) {
                Some(r) => self.r[r] = self.fresh(),
                None => self.store(x, None),
            },
            (Bit | Push | Nop | Di | Ei | Scf | Ccf, _, _) => {}
            (Pop, Some(rr), None) => self.forget_pair(rr),
            (Add, Some(Operand::R16(R16::Hl)), Some(_)) => {
                self.forget_pair(&Operand::R16(R16::Hl));
            }
            (Rlca | Rla | Rrca | Rra | Cpl | Daa, None, None) => {
                self.r[A] = self.fresh();
            }
            // A jump to `@+n` lands inside the straight line with no label to
            // reset at, so what only the fall-through computed is not known
            // after it (review rv143 F1).
            (Jp | Jr, Some(_), Some(t)) if meet::relative_target(t) => self.reset(),
            // A conditional jump or return leaves the line's contents as
            // they are where it falls through.
            (Jp | Jr, Some(_), Some(_)) | (Ret, Some(_), None) => {}
            _ => self.reset(),
        }
    }

    fn ld(&mut self, d: &Operand, s: &Operand) {
        match (reg(d), reg(s)) {
            (Some(r), Some(q)) => self.r[r] = self.r[q],
            (Some(r), None) if bracket(s) => {
                if let Some(at) = post(s) {
                    self.load(r, at);
                    self.forget_pair(&Operand::R16(R16::Hl));
                } else if *s == HL_BYTE || r == A {
                    self.load(r, s);
                } else {
                    self.reset();
                }
            }
            (Some(r), None) => self.r[r] = self.value(s),
            (None, _) if bracket(d) => {
                let v = self.value(s);
                if let Some(at) = post(d) {
                    self.store(at, Some(v));
                    self.forget_pair(&Operand::R16(R16::Hl));
                } else if *d == HL_BYTE || matches!(s, Operand::R8(R8::A)) {
                    self.store(d, Some(v));
                } else {
                    self.reset();
                }
            }
            (None, _) if matches!(d, Operand::R16(R16::Hl | R16::Bc | R16::De)) => {
                match (d, number(s)) {
                    (Operand::R16(rr), Some(n)) => {
                        let n = n as u16;
                        let (hi, lo) = match rr {
                            R16::Bc => (R8::B, R8::C),
                            R16::De => (R8::D, R8::E),
                            _ => (R8::H, R8::L),
                        };
                        self.r[hi as usize] = V::Const((n >> 8) as u8);
                        self.r[lo as usize] = V::Const(n as u8);
                    }
                    _ => self.forget_pair(d),
                }
            }
            _ => self.reset(),
        }
    }
}

/// The section's items with the rewrites made; with `meet`, a label whose
/// every predecessor is visible starts from what they agree on. `all`
/// counts the words of all the code, where a label may be named.
fn rewrite(section: &[Item], all: &HashMap<&str, usize>, meet: bool) -> Vec<Item> {
    let code = Code::build(section.to_vec(), all);
    let items = &code.items;
    let mut out = Vec::with_capacity(items.len());
    let mut s = State::new();
    let mut pending: HashMap<&str, Vec<State>> = HashMap::new(); // jumps' states
    // Whether the line before may fall into the next.
    let mut falls = false;
    let mut i = 0;
    while i < items.len() {
        let item = &items[i];
        let insn = match kind(item) {
            Kind::Label(name) => {
                out.push(item.clone());
                let mut preds = pending.remove(name).unwrap_or_default();
                if falls {
                    preds.push(s.clone());
                }
                let join = code.entry(name).cloned().unwrap_or_default();
                let met = (join.visible && !preds.is_empty()).then(|| State::meet(&preds, s.next));
                if meet::census_meet().is_some() && i > 0 {
                    meet::record(meet::census_row(
                        items,
                        i,
                        name,
                        &join,
                        falls,
                        &preds,
                        met.as_ref(),
                    ));
                }
                match met {
                    Some(m) if meet => {
                        let next = s.next;
                        s = m;
                        s.next = s.next.max(next);
                    }
                    _ => s.reset(),
                }
                // The section's own line starts it; nothing falls into it.
                falls = i > 0;
                i += 1;
                continue;
            }
            Kind::Quiet => {
                out.push(item.clone());
                i += 1;
                continue;
            }
            Kind::Insn(insn) => insn,
            // Code this does not model: kept, and nothing known after it.
            Kind::Other => {
                out.push(item.clone());
                falls = true;
                s.reset();
                i += 1;
                continue;
            }
        };
        if let Some(n) = ind::rewrite(&mut s, &items[i..], &mut out) {
            falls = true;
            i += n;
            continue;
        }
        if let Some(k) = a1_at(&items[i..])
            && let Some(rep) = a1_shortcut(&s, k, &items[i + 4..])
        {
            for r in rep {
                s.step(&r);
                out.push(Item::Insn(r));
            }
            falls = true;
            i += 4;
            continue;
        }
        match (insn.op, insn.x.as_ref(), insn.y.as_ref()) {
            (Mnemonic::Ld | Mnemonic::Ldh, Some(Operand::R8(R8::A)), Some(src)) if bracket(src) => {
                if let Some(v) = s.place(src).and_then(|p| s.known(&p)) {
                    if s.r[A] == v {
                        falls = true;
                        i += 1;
                        continue;
                    }
                    if let Some(r) = (1..R8::ALL.len()).find(|r| s.r[*r] == v) {
                        out.push(Item::Insn(Insn::ld_r(R8::A, R8::ALL[r])));
                        s.r[A] = v;
                        falls = true;
                        i += 1;
                        continue;
                    }
                }
            }
            (Mnemonic::Ld | Mnemonic::Ldh, Some(dst), Some(src)) if bracket(dst) => {
                if let (Some(q), Some(p)) = (reg(src), s.place(dst))
                    && s.known(&p) == Some(s.r[q])
                {
                    falls = true;
                    i += 1;
                    continue;
                }
            }
            _ => {}
        }
        out.push(item.clone());
        if let Some(to) = insn.jump_target()
            && code.entry(&to.0).is_some()
        {
            pending.entry(to.0.as_str()).or_default().push(s.clone());
        }
        falls = !ends_line(insn);
        s.step(insn);
        i += 1;
    }
    out
}

/// `k` when `items` start with A1 for `k`.
fn a1_at(items: &[Item]) -> Option<u8> {
    let [h, a, add, l, ..] = items else {
        return None;
    };
    let is = |item: &Item, insn: Insn| *item == Item::Insn(insn);
    let Item::Insn(Insn {
        op: Mnemonic::Add,
        x: Some(k),
        y: None,
    }) = add
    else {
        return None;
    };
    let k = number(k)?;
    (is(h, Insn::ld_r(R8::H, R8::D))
        && is(a, Insn::ld_r(R8::A, R8::E))
        && is(l, Insn::ld_r(R8::L, R8::A)))
    .then_some(k as u8)
}

/// What stands for A1 for `k` when `HL` already points into the base's
/// record: `None` when it must stay (the flags its `add` sets are read).
fn a1_shortcut(s: &State, k: u8, after: &[Item]) -> Option<Vec<Insn>> {
    if s.r[H] != s.r[D] || live(after, false) {
        return None;
    }
    let delta = s.r[E].plus(k).minus(s.r[L])?;
    let a_live = live(after, true);
    let l = Operand::R8(R8::L);
    let mut rep: Vec<Insn> = match delta {
        0 => vec![],
        1 => vec![Insn::op1(Mnemonic::Inc, l.clone())],
        2 => vec![Insn::op1(Mnemonic::Inc, l.clone()); 2],
        255 => vec![Insn::op1(Mnemonic::Dec, l.clone())],
        254 => vec![Insn::op1(Mnemonic::Dec, l.clone()); 2],
        _ => {
            return Some(vec![
                Insn::ld_r(R8::A, R8::L),
                Insn::alu_n(Mnemonic::Add, delta),
                Insn::ld_r(R8::L, R8::A),
            ]);
        }
    };
    if a_live {
        rep.push(Insn::ld_r(R8::A, R8::L));
    }
    Some(rep)
}
