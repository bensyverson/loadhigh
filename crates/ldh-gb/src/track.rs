//! Register-content tracking between pattern rows (rulings ▸
//! Ninety-second round 9; project/2026-11-15-gb-optimizations-research.md,
//! item 2; patterns.md Errata 71). Each row loads its operands as if
//! nothing were known, so along a straight line of the scripts' and
//! routines' code this follows what each register and some memory bytes
//! hold, as value numbers, and rewrites four things:
//!
//! - an A1 prologue (`ld h, d` / `ld a, e` / `add k` / `ld l, a`) when `H`
//!   already holds `D` and `L` holds `E` plus some `j`: `L` is stepped by
//!   `inc l`, `dec l` or `ld a, l` / `add k - j` / `ld l, a`, or left, and
//!   `A` set only when it is read before it is overwritten; only when the
//!   flags A1's `add` sets are overwritten before anything reads them;
//! - a load of `A` from a byte it, or another register, already holds;
//! - a store of a register to a byte that already holds its value;
//! - with Switches::a_holds, `ld a, n` where `A` already holds `n`, and
//!   `xor a` where it holds 0 and the flags are not read (holds.rs);
//! - with Switches::hold_bytes, `ld b, a` or `ld c, a` where that register
//!   already holds `A`'s value: a copy bytes.rs planted after a reload it
//!   served.
//!
//! What is known is forgotten after every call, restart and unconditional
//! jump, at any instruction this does not model, at a relative jump's
//! landing, and at every label a jump may reach from somewhere unseen; a
//! label whose every way in is seen (the line before, jumps in its
//! section) starts from what they agree on (track/meet.rs), and with
//! loops on a label a later jump reaches too, at the fixpoint of the
//! forward solver (track/walk.rs). Only plain bytes are remembered: work
//! RAM at a constant address, the temporaries and hWide, and a record
//! through `H` equal to `D` as it was at the last label (DE is always a
//! record's base in work RAM or ROM: the owner's, patterns.md §1, or with
//! Switches::hold_de a pointer's, which never points at the temporaries,
//! since K2 refuses to take one's address, calls.rs ▸ `addr`); no
//! interrupt handler writes any of them. A store to one forgets every
//! remembered byte it may share an address with; a store to any other
//! byte, or through an unknown pointer, forgets them all.
//!
//! It reads the typed instructions and blocks of sm83, not their text.

use std::collections::HashMap;

use crate::sm83::{
    Ind, Insn, Item, Mnemonic, Operand, Plain, R8, R16, TempExits, parse_text, print_text,
    temp_byte, without_dead_stores,
};

mod bytes;
mod contract;
mod hold;
mod holds;
mod ind;
mod meet;
mod region;
mod sweep;
mod walk;

pub use contract::label_reads;
pub use meet::{Row as CensusRow, census};
pub use walk::fallbacks;

/// Which of the backend's rewrites run, each measured on and off
/// (project/2026-11-27-typed-backend-design.md ▸ Step 3 for the tracker's
/// steps, ▸ Step 4.2 for the selection rules, which the rows read).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Switches {
    /// A label whose every way in is seen starts from what they agree on
    /// (meet.rs).
    pub meet: bool,
    /// With `meet`, so does a label a later jump reaches (a loop's head,
    /// or a join the block order placed first), at the fixpoint of the
    /// forward solver.
    pub loops: bool,
    /// The meet keeps an equality every way in holds, though each way
    /// numbers the value differently: `A` equal to a byte, `L` to `E`
    /// plus some `k` (meet.rs).
    pub relations: bool,
    /// ind.rs follows `HL` through a bare `inc hl` or `dec hl`.
    pub hl_steps: bool,
    /// ind.rs steps `HL` from the pointer's known offset to the next
    /// prologue's by any distance, carry and all where the pointee may
    /// cross a page, and a join keeps the pointer where every way in
    /// holds it at one offset (step 4.4).
    pub reoffset: bool,
    /// Whether `A` and the flags are live comes from the backward solver
    /// at the table's exact uses, not a look-ahead that stops at a jump.
    pub live_flow: bool,
    /// A constant stored through `HL` is `ld [hl], n`, not `ld a, n` /
    /// `ld c, a` / … / `ld [hl], c` (code.rs ▸ store_const).
    pub const_store: bool,
    /// A byte compare with the constant on the left is the swapped compare
    /// with the constant on the right: `n < x` is `x > n` (cond.rs).
    pub compare_swap: bool,
    /// A byte compare of two places loads the right one into `C` first,
    /// then the left into `A`, with no copy through `B` (cond.rs).
    pub compare_in_c: bool,
    /// `cp 0` before a jump on Z or C is `and a`, which sets Z and C alike
    /// (cond.rs).
    pub cp_zero: bool,
    /// A load of a constant `A` already holds is dropped (track/holds.rs).
    pub a_holds: bool,
    /// A store to an expression temporary (hT0..hT7, hWide) that no way
    /// on reads before it is overwritten is deleted, after the tracker's
    /// rewrites (sm83/temps.rs; leaf Ed4VPL).
    pub dead_temps: bool,
    /// With `dead_temps`, a return (`ret`, `ret cc`) and a jump to a label
    /// of another scripts' or routines' section read no temporary: none is
    /// live there (06 ▸ LIR, Revision 1938; decision fPnNpj). Every other
    /// way out still reads all.
    pub temps_die_at_exits: bool,
    /// A not-taken `jp cc, A` before `jp B` becomes one `jp !cc, B`, with
    /// A's run of code moved after it when nothing falls into it
    /// (jumps/layout.rs).
    pub layout: bool,
    /// A jump to a label whose first instruction is a jump goes straight
    /// to where that one goes (jumps/thread.rs).
    pub thread: bool,
    /// A `jp` to a label of its own section within reach is a `jr`
    /// (jumps/relax.rs).
    pub relax: bool,
    /// A two-byte place shifted by exactly three bits shifts in `B` and
    /// `C`, the form past three bits; at one and two it loses to memory
    /// (arith.rs ▸ shift; step 4.6d).
    pub shift_regs: bool,
    /// Within a call-free region, a pointer cell another pointer takes
    /// `HL` from is held in `DE`, saved at the region's entry and restored
    /// before every way out; its prologues become A1s from `DE`, and a
    /// byte read or written through it `ld a, [de]` / `ld [de], a`
    /// (track/region.rs plants the region, track/hold.rs rewrites; step
    /// 4.6a).
    pub hold_de: bool,
    /// A frame byte or temporary loaded or stored, and loaded again before
    /// a call, is copied to `B` or `C` where that register is dead
    /// (`ld b, a`), so the tracker serves the reload from it; a copy
    /// nothing reads is swept after the walk (track/bytes.rs; step 4.6b).
    pub hold_bytes: bool,
    /// A callee whose first parameter is a pointer receives it in `HL`:
    /// the caller moves that argument's address prologue to just before the
    /// call and drops its stores into the callee's frame, and the callee
    /// spills `HL` to that slot at entry and serves its first prologue from
    /// `HL` (hlargs.rs; step 4.7).
    pub hl_args: bool,
}

impl Switches {
    /// What the compiler runs.
    pub const DEFAULT: Switches = Switches {
        meet: true,
        loops: true,
        relations: true,
        hl_steps: true,
        reoffset: true,
        live_flow: true,
        const_store: true,
        compare_swap: true,
        compare_in_c: true,
        cp_zero: true,
        a_holds: true,
        dead_temps: true,
        temps_die_at_exits: true,
        layout: true,
        thread: true,
        relax: true,
        shift_regs: true,
        hold_de: true,
        hold_bytes: true,
        hl_args: true,
    };
    /// Every step off: the tracker as it was before the meet.
    pub const OFF: Switches = Switches {
        meet: false,
        loops: false,
        relations: false,
        hl_steps: false,
        reoffset: false,
        live_flow: false,
        const_store: false,
        compare_swap: false,
        compare_in_c: false,
        cp_zero: false,
        a_holds: false,
        dead_temps: false,
        temps_die_at_exits: false,
        layout: false,
        thread: false,
        relax: false,
        shift_regs: false,
        hold_de: false,
        hold_bytes: false,
        hl_args: false,
    };
}

thread_local! {
    static SWITCHES: std::cell::Cell<Option<Switches>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the tracker's switches set to `sw` on this thread (for
/// tests, measurement and the differential fuzzer's driver).
pub fn with_switches<R>(sw: Switches, f: impl FnOnce() -> R) -> R {
    let before = SWITCHES.with(|s| s.replace(Some(sw)));
    let r = f();
    SWITCHES.with(|s| s.set(before));
    r
}

/// The switches in force: [`with_switches`]'s, else the default, with a
/// running census's meet.
pub(crate) fn switches() -> Switches {
    let mut sw = SWITCHES.with(|s| s.get()).unwrap_or(Switches::DEFAULT);
    if let Some(m) = meet::census_meet() {
        sw.meet = m;
    }
    sw
}

/// Runs the tracker over the scripts' and routines' sections of `code`,
/// leaving every other section as it is.
pub fn run(code: &str) -> String {
    run_in(code, &[])
}

/// [`run`], where `others` is the rest of the program's text: a label
/// named there is reached from there, so no meet starts it.
pub fn run_in(code: &str, others: &[&str]) -> String {
    let sw = switches();
    let mut all = meet::words(code);
    for text in others {
        for (w, n) in meet::words(text) {
            *all.entry(w).or_insert(0) += n;
        }
    }
    let (items, newline) = parse_text(code);
    let compiled = bank1_labels(&items);
    let exits = if sw.temps_die_at_exits {
        TempExits::Die(&compiled)
    } else {
        TempExits::ReadAll
    };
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
                contract::note(section, &all);
                let planted;
                let section = if sw.hold_bytes {
                    planted = bytes::plant(section, &all);
                    &planted[..]
                } else {
                    section
                };
                let items = if sw.hold_de {
                    held(section, &all, sw)
                } else {
                    walk::rewrite(section, &all, sw)
                };
                // On the tracker's output, so a load it dropped keeps no
                // store.
                let items = if sw.dead_temps {
                    without_dead_stores(items, &all, exits)
                } else {
                    items
                };
                let items = if sw.hold_bytes {
                    bytes::sweep(items, &all)
                } else {
                    items
                };
                out.extend(if sw.hold_de {
                    sweep::sweep(items, &all)
                } else {
                    items
                });
            }
            _ => out.extend(section.iter().cloned()),
        }
    }
    print_text(&out, newline)
}

/// The tracker's walk over a section with the regions that hold a
/// pointer in `DE` planted (Switches::hold_de): walked once with every
/// region the plant's score picks, and again with only those whose reads
/// through `DE` paid for them, when some did not.
fn held(section: &[Item], all: &HashMap<&str, usize>, sw: Switches) -> Vec<Item> {
    let planted = region::plant(section, all, None);
    let first = walk::rewrite(&planted, all, sw);
    let keep = sweep::paying(&first, all);
    if keep.iter().all(|k| *k) {
        return first;
    }
    walk::rewrite(&region::plant(section, all, Some(&keep)), all, sw)
}

/// The global labels of the scripts' and routines' sections among
/// `items`: where a jump lands in compiled code that keeps no temporary
/// live across it (sm83/temps.rs ▸ Exits).
fn bank1_labels(items: &[Item]) -> std::collections::HashSet<String> {
    let mut labels = std::collections::HashSet::new();
    let mut bank1 = false;
    for item in items {
        match item {
            Item::Section(header) => bank1 = header.ends_with(crate::rom0::BANK1),
            Item::Label { name, .. } if bank1 && !name.starts_with('.') => {
                labels.insert(name.clone());
            }
            _ => {}
        }
    }
    labels
}

/// A value: a constant, an unknown, or an unknown plus a constant (mod
/// 256), which is how A1 builds `L` from `E`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum V {
    Const(u8),
    Plus(u64, u8),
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
    /// A temporary or hWide byte, `hT0 + n` as `n` (sm83 ▸ `temp_byte`),
    /// so `hWide + 0` and `hT0 + 8` are one place.
    Hram(u8),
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

/// What is known at a point. Value numbers are minted per region
/// (walk.rs): a region starting at item `i` numbers from `i * STRIDE`,
/// its first numbers standing for values where the region begins (a
/// register's slot, or a class of places the meet found equal), so
/// walking a region again from the same state mints the same numbers and
/// the solver can reach a fixpoint.
#[derive(Clone, PartialEq, Debug)]
struct State {
    r: [V; 7],
    /// `D` at the last label.
    base: V,
    mem: Vec<(Place, V)>,
    next: u64,
    /// What `HL` holds, when the last `rarg` prologue set it (ind.rs).
    ind: Option<ind::At>,
    /// Whether `inc hl` / `dec hl` move `ind` (Switches::hl_steps).
    hl_steps: bool,
    /// Whether a prologue steps `HL` by any distance (Switches::reoffset).
    reoffset: bool,
    /// What `DE` holds, when it was copied from `HL` while `ind` held it
    /// (Switches::hold_de; hold.rs): the same pointer, with `h` and `l`
    /// standing for `D` and `E`.
    de: Option<ind::At>,
    hold_de: bool,
}

/// How far apart regions' numbers start: an item mints at most 15 (a
/// reset, and a landing's reset, at 7 each), a meet one for each of its
/// places.
const STRIDE: u64 = 1 << 32;
/// A boundary's numbers: one for each register and one for the base.
const SLOTS: u64 = 8;

impl State {
    /// Nothing known where the region numbered from `base` begins.
    fn boundary(base: u64, sw: Switches) -> State {
        let mut s = State {
            r: [V::Const(0); 7],
            base: V::Const(0),
            mem: Vec::new(),
            next: base + SLOTS,
            ind: None,
            hl_steps: sw.hl_steps,
            reoffset: sw.reoffset,
            de: None,
            hold_de: sw.hold_de,
        };
        for (i, r) in s.r.iter_mut().enumerate() {
            *r = V::Plus(base + i as u64, 0);
        }
        s.base = s.r[D];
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
        self.de = None;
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
                Plain::Hram(_) => temp_byte(e).map(Place::Hram),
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
                    Operand::R16(R16::Hl) if self.hl_steps => {
                        let at = self.ind_moved(if insn.op == Inc { 1 } else { -1 });
                        self.forget_pair(x);
                        self.ind = at.map(|a| a.at(self.r[H], self.r[L]));
                    }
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
            (Some(r), Some(q)) => {
                self.r[r] = self.r[q];
                if self.hold_de && (r == D || r == E) {
                    self.de_from_hl();
                }
            }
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
/// `live` says whether `A` (true) or the flags are live after it.
fn a1_shortcut(s: &State, k: u8, live: impl Fn(bool) -> bool) -> Option<Vec<Insn>> {
    if s.r[H] != s.r[D] || live(false) {
        return None;
    }
    let delta = s.r[E].plus(k).minus(s.r[L])?;
    let a_live = live(true);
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
