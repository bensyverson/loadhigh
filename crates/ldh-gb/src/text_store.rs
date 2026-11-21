//! Stored texts on the ROM (patterns.md Errata 212): textstore.asm, each
//! [`ldh_ir::lir::TextDesc`] in ROM under `TextDescs`, and the names'
//! tables a `Name` piece or a descriptor's name hole reads.

use std::collections::BTreeMap;

use ldh_ir::lir::{DescPiece, ElemAt, ElemBase, ElemIndex, Program, TextPiece};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::text::lit_label;

/// The routines' assembly.
pub(crate) const STORE: &str = include_str!("textstore.asm");

fn pieces(p: &Program) -> impl Iterator<Item = &TextPiece> {
    crate::text::ops(p).flat_map(|op| op.text_pieces().unwrap_or(&[]))
}

/// Whether the program shows a stored text or a name.
pub(crate) fn any(p: &Program) -> bool {
    // A program that draws no text has no queue, and no TextLit for
    // textstore.asm to call: its stored texts are never shown (a table's
    // or a start value's text in a game that only saves them). Nor does
    // one whose code shows none and copies none: a picked say's texts,
    // laid out at compile time, keep no descriptor (06 Revision 1235).
    let copies = || crate::text::ops(p).any(|op| matches!(op, ldh_ir::lir::Op::TextCopy { .. }));
    p.queue.is_some() && !p.text_descs.is_empty() && copies()
        || pieces(p).any(|x| matches!(x, TextPiece::Stored { .. } | TextPiece::Name { .. }))
}

/// Every names' table, by its literals, numbered in the order met.
fn tables(p: &Program) -> BTreeMap<Vec<usize>, usize> {
    let mut out = BTreeMap::new();
    let mut add = |names: &Vec<usize>| {
        let n = out.len();
        out.entry(names.clone()).or_insert(n);
    };
    for x in pieces(p) {
        if let TextPiece::Name { names, .. } = x {
            add(names);
        }
    }
    for d in p.text_descs.iter().flatten().map(DescPiece::shown) {
        if let DescPiece::Name { names, .. } | DescPiece::CopyName { names, .. } = d {
            add(names);
        }
    }
    out
}

/// A names' table's label.
pub(crate) fn names_label(p: &Program, names: &[usize]) -> Result<String, EmitError> {
    tables(p)
        .get(names)
        .map(|i| format!("TextNames{i}"))
        .ok_or_else(|| EmitError::Lir("a name piece with no table".into()))
}

/// The descriptors and the names' tables.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    a.section(file, 1, "stored texts", "ROM0");
    let tables = tables(p);
    for (names, i) in &tables {
        a.label(format!("TextNames{i}:"));
        if !names.is_empty() {
            let words: Vec<String> = names.iter().map(|&n| lit_label(n)).collect();
            a.op(format!("dw {}", words.join(", ")));
        }
    }
    a.label("TextDescs:");
    if !p.text_descs.is_empty() {
        let words: Vec<String> = (1..=p.text_descs.len())
            .map(|i| format!("TextDesc{i}"))
            .collect();
        a.op(format!("dw {}", words.join(", ")));
    }
    let table = |names: &Vec<usize>| format!("TextNames{}", tables[names]);
    for (i, d) in p.text_descs.iter().enumerate() {
        a.label(format!("TextDesc{}:", i + 1));
        for piece in d {
            a.op(match piece {
                DescPiece::Lit(l) => {
                    let len = p.texts.get(*l).map_or(0, Vec::len);
                    if len > 255 {
                        return Err(EmitError::Lir(format!("a {len}-glyph literal")));
                    }
                    format!("db 1\n\tdw {}", lit_label(*l))
                }
                DescPiece::U8 { address } => format!("db 2\n\tdw {}", hex(*address)),
                DescPiece::U16 { address, width } => {
                    format!("db 3\n\tdw {}\n\tdb {width}", hex(*address))
                }
                DescPiece::Text { address } => format!("db 4\n\tdw {}", hex(*address)),
                DescPiece::Name { address, names } => {
                    format!("db 5\n\tdw {}, {}", hex(*address), table(names))
                }
                DescPiece::CopyU8 { offset } => format!("db 6, {offset}"),
                DescPiece::CopyU16 { offset, width } => format!("db 7, {offset}, {width}"),
                DescPiece::CopyName { offset, names } => {
                    format!("db 8, {offset}\n\tdw {}", table(names))
                }
                DescPiece::Fixed {
                    address,
                    bytes,
                    show,
                } => {
                    let (kind, n) = crate::text::fixed_format(*show);
                    let widest = show.width(*bytes);
                    format!(
                        "db 9\n\tdw {}\n\tdb {widest}, {bytes}, {kind}, {n}",
                        hex(*address)
                    )
                }
                DescPiece::Int { address, ty, show } => {
                    let (kind, n) = crate::text::int_format(*show);
                    let widest = show.int_width(*ty);
                    let spec = crate::text::int_spec(*ty);
                    format!(
                        "db 11\n\tdw {}\n\tdb {widest}, {spec}, {kind}, {n}",
                        hex(*address)
                    )
                }
                DescPiece::CopyInt { offset, ty, show } => {
                    let (kind, n) = crate::text::int_format(*show);
                    let widest = show.int_width(*ty);
                    let spec = crate::text::int_spec(*ty);
                    format!("db 12, {offset}, {widest}, {spec}, {kind}, {n}")
                }
                DescPiece::CopyFixed {
                    offset,
                    bytes,
                    show,
                } => {
                    let (kind, n) = crate::text::fixed_format(*show);
                    let widest = show.width(*bytes);
                    format!("db 10, {offset}, {widest}, {bytes}, {kind}, {n}")
                }
                DescPiece::Elem { at, shown } => elem(at, shown, &table)?,
                DescPiece::CopyGlyphs { offset } => format!("db 14, {offset}"),
            });
        }
        a.op("db 0");
    }
    Ok(())
}

/// [`ldh_ir::lir::Op::TextCopy`]: the text value at `src` shown into the
/// copy at `dst`, its glyphs from `dst + 1` and at most
/// [`ldh_ir::lir::GLYPH_COPY`] of them (textstore.asm's piece 14 shows
/// them), their count at `dst` (04 Revision 1133).
pub(crate) fn copy(a: &mut Asm, p: &Program, dst: u16, src: u16) {
    // A program that shows no stored text holds no TextShowTop, and never
    // shows the copy.
    if !any(p) {
        a.op("xor a");
        a.op(format!("ld [{}], a", hex(dst)));
        return;
    }
    let first = dst.wrapping_add(1);
    let end = first.wrapping_add(ldh_ir::lir::GLYPH_COPY);
    for (word, at) in [("hTextPtr", first), ("hTextEnd", end)] {
        a.op(format!("ld a, LOW({})", hex(at)));
        a.op(format!("ldh [{word}], a"));
        a.op(format!("ld a, HIGH({})", hex(at)));
        a.op(format!("ldh [{word} + 1], a"));
    }
    a.op(format!("ld hl, {}", hex(src)));
    a.op("call TextShowTop");
    a.op("ldh a, [hTextPtr]");
    a.op(format!("sub LOW({})", hex(first)));
    a.op(format!("ld [{}], a", hex(dst)));
}

/// An element piece (04 Revision 1130): `db 13`, its shown piece's
/// kind, `dw` its base and stride, `db` how its index is read (0 none, 1
/// a `u8` at an address, 2 a `u16` at one, 3 a copied `u8`, 4 a copied
/// `u16`), `dw` that address or offset, then the shown piece's operands
/// after its address.
fn elem(
    at: &ElemAt,
    shown: &DescPiece,
    table: &dyn Fn(&Vec<usize>) -> String,
) -> Result<String, EmitError> {
    let base = match at.base {
        ElemBase::Abs(a) => hex(a.wrapping_add(at.offset)),
        ElemBase::Table(n) => format!("Table{n} + {}", at.offset),
    };
    let (mode, operand) = match at.index {
        ElemIndex::None => (0, 0),
        ElemIndex::At { address, wide } => (1 + u8::from(wide), address),
        ElemIndex::Copy { offset, wide } => (3 + u8::from(wide), u16::from(offset)),
    };
    let (kind, rest) = match shown {
        DescPiece::U8 { .. } => (2, String::new()),
        DescPiece::U16 { width, .. } => (3, format!("\n\tdb {width}")),
        DescPiece::Text { .. } => (4, String::new()),
        DescPiece::Name { names, .. } => (5, format!("\n\tdw {}", table(names))),
        DescPiece::Fixed { bytes, show, .. } => {
            let (kind, n) = crate::text::fixed_format(*show);
            let widest = show.width(*bytes);
            (9, format!("\n\tdb {widest}, {bytes}, {kind}, {n}"))
        }
        DescPiece::Int { ty, show, .. } => {
            let (kind, n) = crate::text::int_format(*show);
            let widest = show.int_width(*ty);
            let spec = crate::text::int_spec(*ty);
            (11, format!("\n\tdb {widest}, {spec}, {kind}, {n}"))
        }
        _ => return Err(EmitError::Lir("an element piece showing no place".into())),
    };
    Ok(format!(
        "db 13, {kind}\n\tdw {base}, {}\n\tdb {mode}\n\tdw {}{rest}",
        hex(at.stride),
        hex(operand)
    ))
}
