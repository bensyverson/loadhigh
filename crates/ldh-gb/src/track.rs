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

use std::collections::HashMap;

use crate::flow::{self, Args, Line};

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
    let lines: Vec<&str> = code.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let start = i;
        i += 1;
        while i < lines.len() && !lines[i].starts_with("SECTION") {
            i += 1;
        }
        let section = &lines[start..i];
        if section[0].starts_with("SECTION") && section[0].ends_with(crate::rom0::BANK1) {
            out.extend(rewrite(section, &all, meet));
        } else {
            out.extend(section.iter().map(|l| (*l).to_owned()));
        }
    }
    let mut s = out.join("\n");
    if code.ends_with('\n') {
        s.push('\n');
    }
    s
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

const REGS: [&str; 7] = ["a", "b", "c", "d", "e", "h", "l"];
const A: usize = 0;
const D: usize = 3;
const E: usize = 4;
const H: usize = 5;
const L: usize = 6;

fn reg(name: &str) -> Option<usize> {
    REGS.iter().position(|r| *r == name)
}

fn number(s: &str) -> Option<i64> {
    match s.strip_prefix('$') {
        Some(h) => i64::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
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
        for i in 0..REGS.len() {
            self.r[i] = self.fresh();
        }
        self.base = self.r[D];
        self.mem.clear();
        self.ind = None;
    }

    /// The plain byte an operand like `[hl]` or `[$C123]` names.
    fn place(&self, operand: &str) -> Option<Place> {
        let inner = operand.strip_prefix('[')?.strip_suffix(']')?;
        if inner == "hl" {
            if let (V::Const(h), V::Const(l)) = (self.r[H], self.r[L]) {
                let a = u16::from(h) << 8 | u16::from(l);
                return (0xC000..0xE000).contains(&a).then_some(Place::Abs(a));
            }
            return (self.r[H] == self.base).then_some(Place::Rec(self.r[L]));
        }
        if let Some(n) = inner
            .strip_prefix("hT0 + ")
            .or_else(|| inner.strip_prefix("hWide + "))
        {
            return n
                .bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| Place::Hram(inner.to_owned()));
        }
        let h = inner.strip_prefix('$').filter(|h| h.len() == 4)?;
        let a = u16::from_str_radix(h, 16).ok()?;
        (0xC000..0xE000).contains(&a).then_some(Place::Abs(a))
    }

    fn known(&self, p: &Place) -> Option<V> {
        self.mem.iter().find(|(q, _)| q == p).map(|(_, v)| *v)
    }

    /// A store of `v` to the byte `operand` names: every remembered byte
    /// it may share forgotten, then it remembered if plain.
    fn store(&mut self, operand: &str, v: Option<V>) {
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
    fn load(&mut self, r: usize, operand: &str) {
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
    fn value(&mut self, s: &str) -> V {
        match (reg(s), number(s)) {
            (Some(r), _) => self.r[r],
            (None, Some(n)) => V::Const(n as u8),
            _ => self.fresh(),
        }
    }

    /// Both halves of a register pair forgotten (`af` forgets `A`).
    fn forget_pair(&mut self, rr: &str) {
        for c in rr.chars() {
            if let Some(r) = reg(&c.to_string()) {
                self.r[r] = self.fresh();
            }
        }
    }

    /// What one instruction does to what is known.
    fn step(&mut self, op: &str, args: Args<'_>) {
        match (op, args) {
            ("ld" | "ldh", (Some(d), Some(s))) => self.ld(d, s),
            ("add" | "sub" | "and" | "or" | "xor" | "cp" | "adc" | "sbc", (Some(x), None)) => {
                let a = self.r[A];
                self.r[A] = match (op, x, number(x)) {
                    ("cp", _, _) | ("and" | "or", "a", _) => a,
                    ("xor" | "sub", "a", _) => V::Const(0),
                    ("add", _, Some(k)) => a.plus(k as u8),
                    ("sub", _, Some(k)) => a.plus((k as u8).wrapping_neg()),
                    _ => self.fresh(),
                };
            }
            ("inc" | "dec", (Some(x), None)) => {
                let k = if op == "inc" { 1 } else { 255 };
                match reg(x) {
                    Some(r) => self.r[r] = self.r[r].plus(k),
                    None if x == "[hl]" => self.store(x, None),
                    None if x == "sp" => {}
                    None => self.forget_pair(x),
                }
            }
            ("rl" | "rr" | "rlc" | "rrc" | "sla" | "sra" | "srl" | "swap", (Some(x), None))
            | ("set" | "res", (Some(_), Some(x))) => match reg(x) {
                Some(r) => self.r[r] = self.fresh(),
                None => self.store(x, None),
            },
            ("bit" | "push" | "nop" | "di" | "ei" | "scf" | "ccf", _) => {}
            ("pop", (Some(rr), None)) => self.forget_pair(rr),
            ("add", (Some("hl"), Some(_))) => self.forget_pair("hl"),
            ("rlca" | "rla" | "rrca" | "rra" | "cpl" | "daa", (None, None)) => {
                self.r[A] = self.fresh();
            }
            // A jump to `@+n` lands inside the straight line with no label to
            // reset at, so what only the fall-through computed is not known
            // after it (review rv143 F1).
            ("jp" | "jr", (Some(_), Some(t))) if t.starts_with('@') => self.reset(),
            // A conditional jump or return leaves the line's contents as
            // they are where it falls through.
            ("jp" | "jr", (Some(_), Some(_))) | ("ret", (Some(_), None)) => {}
            _ => self.reset(),
        }
    }

    fn ld(&mut self, d: &str, s: &str) {
        let post = |x: &str| {
            ["[hl+]", "[hli]", "[hl-]", "[hld]"]
                .contains(&x)
                .then_some("[hl]")
        };
        match (reg(d), reg(s)) {
            (Some(r), Some(q)) => self.r[r] = self.r[q],
            (Some(r), None) if s.starts_with('[') => {
                if let Some(at) = post(s) {
                    self.load(r, at);
                    self.forget_pair("hl");
                } else if s == "[hl]" || r == A {
                    self.load(r, s);
                } else {
                    self.reset();
                }
            }
            (Some(r), None) => self.r[r] = self.value(s),
            (None, _) if d.starts_with('[') => {
                let v = self.value(s);
                if let Some(at) = post(d) {
                    self.store(at, Some(v));
                    self.forget_pair("hl");
                } else if d == "[hl]" || s == "a" {
                    self.store(d, Some(v));
                } else {
                    self.reset();
                }
            }
            (None, _) if ["hl", "bc", "de"].contains(&d) => match number(s) {
                Some(n) => {
                    let n = n as u16;
                    let (hi, lo) = (&d[..1], &d[1..]);
                    self.r[reg(hi).unwrap_or(H)] = V::Const((n >> 8) as u8);
                    self.r[reg(lo).unwrap_or(L)] = V::Const(n as u8);
                }
                None => self.forget_pair(d),
            },
            _ => self.reset(),
        }
    }
}

/// The section's lines with the rewrites made; with `meet`, a label whose
/// every predecessor is visible starts from what they agree on. `all`
/// counts the words of all the code, where a label may be named.
fn rewrite(lines: &[&str], all: &HashMap<&str, usize>, meet: bool) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut s = State::new();
    let joins = meet::scan(lines, all);
    let mut pending: HashMap<&str, Vec<State>> = HashMap::new(); // jumps' states
    // Whether the line before may fall into the next.
    let mut falls = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Line::Label(name) = flow::parse(line) {
            out.push(line.to_owned());
            let mut preds = pending.remove(name).unwrap_or_default();
            if falls {
                preds.push(s.clone());
            }
            let join = joins.get(name).cloned().unwrap_or_default();
            let met = (join.visible && !preds.is_empty()).then(|| State::meet(&preds, s.next));
            if meet::census_meet().is_some() && i > 0 {
                meet::record(meet::census_row(
                    lines,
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
        let (op, args) = match flow::parse(line) {
            Line::Quiet => {
                out.push(line.to_owned());
                i += 1;
                continue;
            }
            Line::Label(_) => unreachable!("labels are met above"),
            Line::Insn(op, args) => (op, args),
        };
        if let Some(n) = ind::rewrite(&mut s, &lines[i..], &mut out) {
            falls = true;
            i += n;
            continue;
        }
        if let Some(k) = a1_at(&lines[i..])
            && let Some(rep) = a1_shortcut(&s, k, &lines[i + 4..])
        {
            for r in rep {
                if let Line::Insn(op, args) = flow::parse(&r) {
                    s.step(op, args);
                }
                out.push(r);
            }
            falls = true;
            i += 4;
            continue;
        }
        match (op, args) {
            ("ld" | "ldh", (Some("a"), Some(src))) if src.starts_with('[') => {
                if let Some(v) = s.place(src).and_then(|p| s.known(&p)) {
                    if s.r[A] == v {
                        falls = true;
                        i += 1;
                        continue;
                    }
                    if let Some(r) = (1..REGS.len()).find(|r| s.r[*r] == v) {
                        out.push(format!("\tld a, {}", REGS[r]));
                        s.r[A] = v;
                        falls = true;
                        i += 1;
                        continue;
                    }
                }
            }
            ("ld" | "ldh", (Some(dst), Some(src))) if dst.starts_with('[') => {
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
        out.push(line.to_owned());
        if let Some(to) = meet::jump_target(op, args)
            && joins.contains_key(to)
        {
            pending.entry(to).or_default().push(s.clone());
        }
        falls = !meet::ends_line(op, args);
        s.step(op, args);
        i += 1;
    }
    out
}

/// `k` when `lines` start with A1 for `k`.
fn a1_at(lines: &[&str]) -> Option<u8> {
    let [h, a, add, l, ..] = lines else {
        return None;
    };
    let k = add.strip_prefix("\tadd ").and_then(number)?;
    (*h == "\tld h, d" && *a == "\tld a, e" && *l == "\tld l, a").then_some(k as u8)
}

/// What stands for A1 for `k` when `HL` already points into the base's
/// record: `None` when it must stay (the flags its `add` sets are read).
fn a1_shortcut(s: &State, k: u8, after: &[&str]) -> Option<Vec<String>> {
    if s.r[H] != s.r[D] || flow::live(after, false) {
        return None;
    }
    let delta = s.r[E].plus(k).minus(s.r[L])?;
    let a_live = flow::live(after, true);
    let mut rep: Vec<&str> = match delta {
        0 => vec![],
        1 => vec!["inc l"],
        2 => vec!["inc l", "inc l"],
        255 => vec!["dec l"],
        254 => vec!["dec l", "dec l"],
        _ => {
            return Some(vec![
                "\tld a, l".into(),
                format!("\tadd {delta}"),
                "\tld l, a".into(),
            ]);
        }
    };
    if a_live {
        rep.push("ld a, l");
    }
    Some(rep.into_iter().map(|r| format!("\t{r}")).collect())
}
