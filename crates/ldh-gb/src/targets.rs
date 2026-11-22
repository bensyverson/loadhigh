//! `await menu targets arr` on the ROM (leaf FNLNGa): the site's ROM
//! descriptor (targets.asm's TG_* layout) and the code that builds its
//! menu descriptor in work RAM when it opens, an entry at a time, and
//! steps that block as any menu's. Embedded only in a program with one.

use ldh_ir::lir::{MenuWait, Program, TARGET_LIT, Targets, TextWait, TextWaitRun};

use crate::asm::{Asm, hex};
use crate::text::lit_label;

pub(crate) const TARGETS: &str = include_str!("targets.asm");

/// The targets menu site `w` is, if it is one.
pub(crate) fn of(w: &TextWait) -> Option<(&MenuWait, &Targets)> {
    match &w.run {
        TextWaitRun::Menu(m) => m.targets.as_ref().map(|t| (m, t)),
        _ => None,
    }
}

/// Whether some site is a `menu targets`.
pub(crate) fn any(p: &Program) -> bool {
    p.text_waits.iter().any(|w| of(w).is_some())
}

/// The block's tables: its cells, enabled bytes, entry indexes, writes
/// and literals, in that order after its head (lir::Targets::bytes).
fn tables(t: &Targets) -> [u16; 5] {
    let n = u16::from(t.count);
    let cells = t.block + Targets::HEAD;
    let enabled = cells + 2 * n;
    let indexes = enabled + n;
    let writes = indexes + n;
    let lits = writes + 4 * n;
    [cells, enabled, indexes, writes, lits]
}

/// Site `i`'s ROM descriptor, under its `TwDesc` label.
pub(crate) fn desc(a: &mut Asm, i: usize, tear: u8, m: &MenuWait, t: &Targets) {
    let flags =
        tear | u8::from(m.wrap) << 1 | u8::from(m.across) << 2 | u8::from(m.cursor.is_some()) << 3;
    let [cells, enabled, indexes, writes, lits] = tables(t);
    let (mark, space) = m
        .cursor
        .map_or(("0".to_owned(), "0".to_owned()), |(mk, sp)| {
            (lit_label(mk), lit_label(sp))
        });
    a.label(format!("TwDesc{i}"));
    a.op(format!("dw {}", hex(t.block)));
    // The menu descriptor with no items (textwait.asm ▸ MD_*).
    a.op(format!("db 1, {flags}, 0, $FF"));
    a.op(format!(
        "dw {}, {}, {mark}, {space}",
        hex(cells),
        hex(enabled)
    ));
    a.op("db 0");
    a.op(format!("dw {}", hex(writes)));
    // The scratch (targets.asm ▸ TB_*).
    a.op(format!(
        "dw TwDesc{i}, {}, {}, 0, 0",
        hex(indexes),
        hex(lits)
    ));
    a.op("db 0, 0, 0");
    let flags2 = u8::from(m.across) | u8::from(t.whole) << 1;
    a.op(format!("db {}, {flags2}, {}", t.shown(m.across), t.col));
    let mark = m.cursor.map_or("0".to_owned(), |(mk, _)| lit_label(mk));
    a.op(format!("dw {mark}, {}", lit_label(t.blank)));
    for &(write, cell) in &t.places {
        a.op(format!("dw {}, {}", hex(write), hex(cell)));
    }
    debug_assert_eq!(TARGET_LIT, 131, "targets.asm ▸ TARGET_LIT");
}

/// The code that opens site `site`: its block built from the entries
/// living now. Out: HL = the block, the step's descriptor. A, BC die.
pub(crate) fn open(a: &mut Asm, site: usize, t: &Targets) {
    a.op("push de");
    a.op(format!("ld hl, TwDesc{site}"));
    a.op("call TgOpen");
    for e in 0..u16::from(t.count) {
        let entry = t.base.wrapping_add(t.stride.wrapping_mul(e));
        let skip = a.fresh();
        a.op(format!("ld a, [{}]", hex(entry.wrapping_add(t.hp))));
        a.op("and a");
        a.op(format!("jr z, {skip}"));
        a.op(format!("ld hl, {}", hex(entry.wrapping_add(t.name))));
        a.op(format!("ld a, {e}"));
        a.op("call TgItem");
        a.label(skip);
    }
    a.op("call TgFinish");
    a.op("pop de");
    a.op(format!("ld hl, {}", hex(t.block)));
}

/// A = the ended menu's index: a pick's item as its entry's index in the
/// array, a Back's as it is. HL dies.
pub(crate) fn pick_entry(a: &mut Asm, state: u16, t: &Targets) {
    let [_, _, indexes, _, _] = tables(t);
    let back = a.fresh();
    a.op(format!(
        "ld a, [{}]",
        hex(state + crate::text_waits::TW_INDEX)
    ));
    a.op("ld l, a");
    a.op(format!(
        "ld a, [{}]",
        hex(state + crate::text_waits::TW_TAG)
    ));
    a.op("and a");
    a.op("ld a, l");
    a.op(format!("jr nz, {back}"));
    a.op(format!("add LOW({})", hex(indexes)));
    a.op("ld l, a");
    a.op(format!("ld a, HIGH({})", hex(indexes)));
    a.op("adc 0");
    a.op("ld h, a");
    a.op("ld a, [hl]");
    a.label(back);
}
