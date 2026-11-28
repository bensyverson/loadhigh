// file-length: exempt (one calling-convention rewrite; the caller and callee sides guard each other's edits and read together)
//! A callee's first pointer argument in `HL` (Switches::hl_args; step 4.7,
//! leaf waj8Ce; project/2026-11-27-typed-backend-design.md ▸ Step 4 ▸ item 8).
//!
//! A `proc`/`fn` whose first parameter arrives by address keeps that
//! parameter's two-byte pointer slot at the start of its frame (frames.rs
//! lays parameters out first). The lowering stores the argument's address
//! into that slot and the callee reads it back with a `rarg` prologue
//! (patterns.md §1). This pass moves the address into `HL` across the call
//! instead:
//!
//! - the caller moves the first argument's address prologue to just before
//!   the `call` and drops the four stores into the callee's slot, so `HL`
//!   holds the pointer at the call (a `Far<r>` trampoline clobbers `A` only,
//!   so it forwards `HL` untouched);
//! - the callee spills `HL` to the slot at entry (so every later read of the
//!   slot still finds the pointer) and serves its first `rarg` prologue from
//!   `HL` where `HL` reaches it intact.
//!
//! Both sides of every call change together: the convention is applied to a
//! routine only when every call of it in the scripts' bank is rewritable and
//! nothing reaches its entry or trampoline indirectly. The interpreter is
//! unaffected; this is a rewrite on the typed SM83 list, not on LIR (Ben's
//! ruling, 06 Revision 1933). The frame-layout fact it reads is
//! `lir::Routine::first_ptr`.

use std::collections::{HashMap, HashSet};

use crate::sm83::{
    Code, Effects, Expr, Flow, Ind, Insn, Item, Kind, Mnemonic, Operand, Plain, R8, R16, kind,
    parse_text, print_text,
};

/// One routine the convention may apply to: its entry label, its trampoline
/// label when banked, and its first parameter's pointer slot.
#[derive(Clone, Debug)]
pub struct Fact {
    pub entry: String,
    pub far: Option<String>,
    pub ptr: u16,
}

/// The scripts'-bank sections of `code` with the first-pointer convention
/// applied where every call of a routine agrees to it.
pub fn run(code: &str, facts: &[Fact]) -> String {
    if facts.is_empty() {
        return code.to_owned();
    }
    let (items, newline) = parse_text(code);
    let items = apply(items, facts);
    print_text(&items, newline)
}

/// A section's span in the item list and whether it is the scripts' bank.
struct Sect {
    start: usize,
    end: usize,
    bank1: bool,
}

fn sections(items: &[Item]) -> Vec<Sect> {
    let mut out = Vec::new();
    let mut start = None;
    let mut bank1 = false;
    for (i, item) in items.iter().enumerate() {
        if let Item::Section(header) = item {
            if let Some(s) = start {
                out.push(Sect {
                    start: s,
                    end: i,
                    bank1,
                });
            }
            start = Some(i);
            bank1 = header.ends_with(crate::rom0::BANK1);
        }
    }
    if let Some(s) = start {
        out.push(Sect {
            start: s,
            end: items.len(),
            bank1,
        });
    }
    out
}

/// The edits the convention makes, as item indices in the whole list: items
/// to drop, and items to insert before an index. A serve's insertion is kept
/// apart until every routine is planned: when the prologue it serves is also
/// a call's first argument, the caller-side move drops the offset step the
/// insertion sits at and re-inserts the whole prologue before the call, so
/// the insertion would survive the drop as a dead instruction.
#[derive(Default)]
struct Edits {
    drop: HashSet<usize>,
    insert: HashMap<usize, Vec<Item>>,
    serve: HashMap<usize, Vec<Item>>,
}

impl Edits {
    fn merge(&mut self, other: Edits) {
        self.drop.extend(other.drop);
        for (k, v) in other.insert {
            self.insert.entry(k).or_default().extend(v);
        }
        for (k, v) in other.serve {
            self.serve.entry(k).or_default().extend(v);
        }
    }
    /// Move each serve insertion into the plain insertions unless a caller
    /// move drops its index (the move carries the offset step itself).
    fn settle_serves(&mut self) {
        for (k, v) in self.serve.drain() {
            if !self.drop.contains(&k) {
                self.insert.entry(k).or_default().extend(v);
            }
        }
    }
    fn is_empty(&self) -> bool {
        self.drop.is_empty() && self.insert.is_empty() && self.serve.is_empty()
    }
}

fn apply(items: Vec<Item>, facts: &[Fact]) -> Vec<Item> {
    let sects = sections(&items);
    let mut edits = Edits::default();
    for fact in facts {
        if let Some(e) = plan_routine(&items, &sects, fact) {
            edits.merge(e);
        }
    }
    edits.settle_serves();
    if edits.is_empty() {
        return items;
    }
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        if let Some(ins) = edits.insert.remove(&i) {
            out.extend(ins);
        }
        if !edits.drop.contains(&i) {
            out.push(item);
        }
    }
    out
}

fn ld(item: &Item, dst: Operand, src: Operand) -> bool {
    matches!(item, Item::Insn(i) if i.op == Mnemonic::Ld && i.x == Some(dst) && i.y == Some(src))
}

fn store_a(item: &Item, addr: u16) -> bool {
    ld(
        item,
        Operand::Mem(Expr(format!("${addr:04X}"))),
        Operand::R8(R8::A),
    )
}

/// The four stores of `HL` into the pointer slot at `ptr`:
/// `ld a, l / ld [ptr], a / ld a, h / ld [ptr+1], a`.
fn hl_store(items: &[Item], at: usize, ptr: u16) -> bool {
    at + 4 <= items.len()
        && ld(&items[at], Operand::R8(R8::A), Operand::R8(R8::L))
        && store_a(&items[at + 1], ptr)
        && ld(&items[at + 2], Operand::R8(R8::A), Operand::R8(R8::H))
        && store_a(&items[at + 3], ptr + 1)
}

/// `ld a, LOW($XXXX)` as the Abs address form writes it: the address XXXX.
fn low_load(item: &Item) -> Option<u16> {
    let Item::Insn(i) = item else { return None };
    if i.op != Mnemonic::Ld || i.x != Some(Operand::R8(R8::A)) {
        return None;
    }
    let Some(Operand::Imm(e)) = &i.y else {
        return None;
    };
    let h = e.0.strip_prefix("LOW($")?.strip_suffix(')')?;
    u16::from_str_radix(h, 16).ok()
}

/// The Abs address form's four stores into the slot at `ptr`:
/// `ld a, LOW(x) / ld [ptr], a / ld a, HIGH(x) / ld [ptr+1], a`. Returns x.
fn abs_store(items: &[Item], at: usize, ptr: u16) -> Option<u16> {
    if at + 4 > items.len() {
        return None;
    }
    let x = low_load(&items[at])?;
    let Item::Insn(hi) = &items[at + 2] else {
        return None;
    };
    let high_ok = hi.op == Mnemonic::Ld
        && hi.x == Some(Operand::R8(R8::A))
        && matches!(&hi.y, Some(Operand::Imm(e)) if e.0 == format!("HIGH(${x:04X})"));
    (high_ok && store_a(&items[at + 1], ptr) && store_a(&items[at + 3], ptr + 1)).then_some(x)
}

/// How a call's first pointer argument reaches its slot: an `Ind`/`rarg`
/// prologue whose address is computed into `HL`, or an `Abs` constant address.
enum ArgStore {
    Ind {
        prologue: usize,
        len: usize,
        store: usize,
    },
    Abs {
        addr: u16,
        store: usize,
    },
}

/// The `rarg` load `ld hl, x / ld a, [hl+] / ld h, [hl]` at `at`: the slot
/// `x` it reads. The offset step that follows is separate.
fn rarg_load(items: &[Item], at: usize) -> Option<u16> {
    if at + 3 > items.len() {
        return None;
    }
    let Item::Insn(i) = &items[at] else {
        return None;
    };
    if i.op != Mnemonic::Ld || i.x != Some(Operand::R16(R16::Hl)) {
        return None;
    }
    let Some(Operand::Imm(e)) = &i.y else {
        return None;
    };
    let x = e.literal()? as u16;
    (ld(&items[at + 1], Operand::R8(R8::A), Operand::Ind(Ind::HlInc))
        && ld(&items[at + 2], Operand::R8(R8::H), Operand::Ind(Ind::Hl)))
    .then_some(x)
}

/// The flat (non-crossing) prologue that ends just before the store at `st`:
/// its load's start, the slot it reads, and its length (4 at offset 0, 5 at
/// offset k). None for the wide form or anything else.
fn prologue_before_store(items: &[Item], st: usize) -> Option<(usize, u16, usize)> {
    // Offset 0: load(3) + `ld l, a`.
    if st >= 4
        && ld(&items[st - 1], Operand::R8(R8::L), Operand::R8(R8::A))
        && let Some(x) = rarg_load(items, st - 4)
    {
        return Some((st - 4, x, 4));
    }
    // Offset k: load(3) + `add k` + `ld l, a`.
    if st >= 5
        && ld(&items[st - 1], Operand::R8(R8::L), Operand::R8(R8::A))
        && matches!(&items[st - 2], Item::Insn(i) if i.op == Mnemonic::Add && matches!(i.x, Some(Operand::Imm(_))))
        && let Some(x) = rarg_load(items, st - 5)
    {
        return Some((st - 5, x, 5));
    }
    None
}

/// A call of the routine: `call entry` or `call far`.
fn calls_routine(item: &Item, fact: &Fact) -> bool {
    let Item::Insn(i) = item else { return false };
    if i.op != Mnemonic::Call {
        return false;
    }
    let Some(t) = i.target() else { return false };
    t.0 == fact.entry || fact.far.as_deref() == Some(t.0.as_str())
}

/// Plan the convention for one routine; None unless every call agrees and
/// nothing reaches the routine indirectly.
fn plan_routine(items: &[Item], sects: &[Sect], fact: &Fact) -> Option<Edits> {
    let mut calls: Vec<usize> = Vec::new();
    for s in sects.iter().filter(|s| s.bank1) {
        for (j, item) in items[s.start..s.end].iter().enumerate() {
            if calls_routine(item, fact) {
                calls.push(s.start + j);
            }
        }
    }
    if calls.is_empty() {
        return None;
    }
    if items.iter().any(|it| indirectly_names(it, fact)) {
        return None;
    }
    let entry_at = find_label(items, sects, &fact.entry)?;
    let mut edits = Edits::default();
    // Caller side: move each first-argument prologue to before its call and
    // drop the stores (Ind), or replace the Abs stores with `ld hl, addr`.
    for &call in &calls {
        match find_store(items, sects, call, fact.ptr)? {
            ArgStore::Ind {
                prologue,
                len,
                store,
            } => {
                if !movable(items, sects, prologue, store, call, true) {
                    return None;
                }
                for i in prologue..store + 4 {
                    edits.drop.insert(i);
                }
                let pro: Vec<Item> = items[prologue..prologue + len].to_vec();
                edits.insert.entry(call).or_default().extend(pro);
            }
            ArgStore::Abs { addr, store } => {
                if !movable(items, sects, store, store, call, false) {
                    return None;
                }
                for i in store..store + 4 {
                    edits.drop.insert(i);
                }
                edits
                    .insert
                    .entry(call)
                    .or_default()
                    .push(Item::Insn(Insn::op2(
                        Mnemonic::Ld,
                        Operand::R16(R16::Hl),
                        Operand::Imm(Expr(format!("${addr:04X}"))),
                    )));
            }
        }
    }
    // Callee side: spill HL to the slot at entry so every later read of it
    // still finds the pointer, and serve the first prologue from HL where HL
    // reaches it intact (the spill leaves HL alone).
    let spill = vec![
        Item::Insn(Insn::ld_r(R8::A, R8::L)),
        Item::Insn(Insn::op2(
            Mnemonic::Ld,
            Operand::Mem(Expr(format!("${:04X}", fact.ptr))),
            Operand::R8(R8::A),
        )),
        Item::Insn(Insn::ld_r(R8::A, R8::H)),
        Item::Insn(Insn::op2(
            Mnemonic::Ld,
            Operand::Mem(Expr(format!("${:04X}", fact.ptr + 1))),
            Operand::R8(R8::A),
        )),
    ];
    edits.insert.entry(entry_at + 1).or_default().extend(spill);
    serve_first_prologue(items, sects, entry_at, fact.ptr, &mut edits);
    Some(edits)
}

/// Whether the item names the entry or trampoline other than as a call.
fn indirectly_names(item: &Item, fact: &Fact) -> bool {
    let names = |e: &Expr| e.0 == fact.entry || fact.far.as_deref() == Some(e.0.as_str());
    match item {
        Item::Insn(i) => {
            if i.op == Mnemonic::Call {
                return false;
            }
            for o in [&i.x, &i.y].into_iter().flatten() {
                match o {
                    Operand::Imm(e) | Operand::Mem(e) if names(e) => return true,
                    _ => {}
                }
            }
            false
        }
        Item::Data(_, values) => values.iter().any(names),
        _ => false,
    }
}

fn find_label(items: &[Item], sects: &[Sect], name: &str) -> Option<usize> {
    for s in sects.iter().filter(|s| s.bank1) {
        for (j, item) in items[s.start..s.end].iter().enumerate() {
            if matches!(item, Item::Label { name: n, .. } if n == name) {
                return Some(s.start + j);
            }
        }
    }
    None
}

fn sect_of(sects: &[Sect], i: usize) -> usize {
    sects
        .iter()
        .position(|s| s.start <= i && i < s.end)
        .unwrap()
}

/// Find the first-argument store feeding the call at `call`: scan back over
/// straight-line argument preparation to the store of the pointer into
/// `ptr`, either the `HL` stores with their `rarg` prologue or the Abs
/// constant-address stores.
fn find_store(items: &[Item], sects: &[Sect], call: usize, ptr: u16) -> Option<ArgStore> {
    let s = &sects[sect_of(sects, call)];
    let mut i = call;
    while i > s.start {
        i -= 1;
        if hl_store(items, i, ptr) {
            let (prologue, _src, len) = prologue_before_store(items, i)?;
            return (prologue >= s.start).then_some(ArgStore::Ind {
                prologue,
                len,
                store: i,
            });
        }
        if let Some(addr) = abs_store(items, i, ptr) {
            return Some(ArgStore::Abs { addr, store: i });
        }
        match kind(&items[i]) {
            Kind::Insn(insn) => {
                let e = Effects::of(insn)?;
                if e.flow != Flow::Next {
                    return None;
                }
            }
            Kind::Label(_) | Kind::Other => return None,
            Kind::Quiet => {}
        }
    }
    None
}

/// Whether the edit is safe: the dropped span and the insertion point before
/// the call lie outside every relative jump's span, and (for the Ind form)
/// nothing between the prologue's old and new positions writes its source.
fn movable(
    items: &[Item],
    sects: &[Sect],
    from: usize,
    store: usize,
    call: usize,
    ind: bool,
) -> bool {
    let sect = &sects[sect_of(sects, call)];
    let code = Code::build(items[sect.start..sect.end].to_vec(), &HashMap::new());
    if code.declines() {
        return false;
    }
    let reaches = code.reaches();
    let blocked = |pos: usize| {
        reaches.iter().any(|r| match *r {
            Some((_, a, b)) => a <= pos && pos < b,
            None => true,
        })
    };
    let rel = |x: usize| x - sect.start;
    if (from..store + 4).any(|x| blocked(rel(x))) || blocked(rel(call)) {
        return false;
    }
    if !ind {
        return true;
    }
    let Some(src) = rarg_load(items, from) else {
        return false;
    };
    (store..call).all(|i| !writes_addr(&items[i], src) && !writes_addr(&items[i], src + 1))
}

/// Whether the item stores to the absolute address `addr`.
fn writes_addr(item: &Item, addr: u16) -> bool {
    let Item::Insn(i) = item else { return false };
    match i.op {
        Mnemonic::Ld | Mnemonic::Ldh => match &i.x {
            Some(Operand::Mem(e)) => e
                .plain()
                .is_some_and(|p| matches!(p, Plain::Abs(a) if a == addr)),
            _ => false,
        },
        // A read-modify-write through a pointer could reach it; the argument
        // stores here are absolute, so treat any indirect write as a risk.
        Mnemonic::Inc | Mnemonic::Dec | Mnemonic::Set | Mnemonic::Res => {
            matches!(i.x, Some(Operand::Ind(_)))
        }
        _ => false,
    }
}

/// Serve the callee's first `rarg` prologue for `ptr` from `HL`, where `HL`
/// reaches it intact from the entry (the spill leaves `HL` alone). Returns
/// whether it served; false when the prologue is not reached with `HL` intact
/// or its form is not servable. False only skips this serving, not the
/// convention: the entry spill still carries the pointer for the prologue's
/// own load of the slot.
fn serve_first_prologue(
    items: &[Item],
    sects: &[Sect],
    entry_at: usize,
    ptr: u16,
    edits: &mut Edits,
) -> bool {
    let s = &sects[sect_of(sects, entry_at)];
    let mut i = entry_at + 1;
    while i < s.end {
        if let Some(x) = rarg_load(items, i) {
            return x == ptr && try_serve(items, sects, i, edits);
        }
        match kind(&items[i]) {
            Kind::Insn(insn) => {
                let Some(e) = Effects::of(insn) else {
                    return false;
                };
                if e.writes.contains(R8::H) || e.writes.contains(R8::L) || e.flow != Flow::Next {
                    return false;
                }
            }
            Kind::Label(_) | Kind::Other => return false,
            Kind::Quiet => {}
        }
        i += 1;
    }
    false
}

/// Rewrite the prologue whose load is at `i` to step from `HL`: the load of
/// the slot goes, the offset step stays, built from `L`. Returns whether it
/// made the edit.
fn try_serve(items: &[Item], sects: &[Sect], i: usize, edits: &mut Edits) -> bool {
    let sect = &sects[sect_of(sects, i)];
    let code = Code::build(items[sect.start..sect.end].to_vec(), &HashMap::new());
    if code.declines() {
        return false;
    }
    let reaches = code.reaches();
    let blocked = |pos: usize| {
        reaches.iter().any(|r| match *r {
            Some((_, a, b)) => a <= pos && pos < b,
            None => true,
        })
    };
    let rel = |x: usize| x - sect.start;
    let load_end = i + 3;
    if load_end >= sect.end {
        return false;
    }
    // Offset 0: `ld l, a` follows the load; HL already holds the pointer.
    if ld(&items[load_end], Operand::R8(R8::L), Operand::R8(R8::A)) {
        if (i..load_end + 1).any(|x| blocked(rel(x))) {
            return false;
        }
        for x in i..load_end + 1 {
            edits.drop.insert(x);
        }
        return true;
    }
    // Offset k: `add k / ld l, a`; the wide form (a `jr` after) keeps its load.
    let Item::Insn(add) = &items[load_end] else {
        return false;
    };
    if add.op != Mnemonic::Add || !matches!(add.x, Some(Operand::Imm(_))) {
        return false;
    }
    if load_end + 2 >= sect.end
        || !ld(&items[load_end + 1], Operand::R8(R8::L), Operand::R8(R8::A))
        || matches!(&items[load_end + 2], Item::Insn(j) if j.op == Mnemonic::Jr)
    {
        return false;
    }
    if (i..load_end + 2).any(|x| blocked(rel(x))) {
        return false;
    }
    for x in i..load_end {
        edits.drop.insert(x);
    }
    // Kept apart from the plain insertions: a caller move of this same
    // prologue drops the `add k` at load_end, and `settle_serves` then skips
    // this item instead of leaving it dead at a dropped index.
    edits
        .serve
        .entry(load_end)
        .or_default()
        .push(Item::Insn(Insn::ld_r(R8::A, R8::L)));
    true
}
