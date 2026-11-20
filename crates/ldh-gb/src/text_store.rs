//! Stored texts on the ROM (patterns.md Errata 212): textstore.asm, each
//! [`ldh_ir::lir::TextDesc`] in ROM under `TextDescs`, and the names'
//! tables a `Name` piece or a descriptor's name hole reads.

use std::collections::BTreeMap;

use ldh_ir::lir::{DescPiece, Op, Program, TextPiece};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::text::lit_label;

/// The routines' assembly.
pub(crate) const STORE: &str = include_str!("textstore.asm");

fn pieces(p: &Program) -> impl Iterator<Item = &TextPiece> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .flat_map(|op| match op {
            Op::Text { pieces, .. } => pieces.as_slice(),
            _ => &[],
        })
}

/// Whether the program shows a stored text or a name.
pub(crate) fn any(p: &Program) -> bool {
    // A program that draws no text has no queue, and no TextLit for
    // textstore.asm to call: its stored texts are never shown (a table's
    // or a start value's text in a game that only saves them).
    p.queue.is_some() && !p.text_descs.is_empty()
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
    for d in p.text_descs.iter().flatten() {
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
                DescPiece::CopyFixed {
                    offset,
                    bytes,
                    show,
                } => {
                    let (kind, n) = crate::text::fixed_format(*show);
                    let widest = show.width(*bytes);
                    format!("db 10, {offset}, {widest}, {bytes}, {kind}, {n}")
                }
            });
        }
        a.op("db 0");
    }
    Ok(())
}
