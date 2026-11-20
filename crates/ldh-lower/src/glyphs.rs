//! The game font's numbering and the write queue's bytes, once every
//! script is lowered. Numbering (09 ▸ Subsetting and numbering): the
//! glyphs the program's literals use, most-used first by how often they
//! occur, each literal counted once, ties by code point; a glyph only a
//! `u8` hole shows (a decimal digit) occurs in no literal, so it counts 0
//! and comes after them (a reading of 09, which names only literals).
//! Numbers start at 1: tile 0 stays blank for the background map's
//! never-written cells (06 ▸ Memory layout ▸ VRAM).
//! The queue (06 ▸ Memory layout) is placed past the scene union, on a
//! page, with the text buffer K9's pieces are copied into behind it.

use std::collections::HashMap;

use ldh_ir::lir::{DescPiece, FIRST_GLYPH, Op, QueueRecords, Symbol, TextPiece, WriteQueue};
use ldh_target::Profile;

use crate::LowerError;
use crate::code::ScriptCode;
use crate::text::{Literals, MAX_TEXT};

/// One byte a glyph while its number is 1 to 253 (0 is the blank tile,
/// `lir::BLANK_TILE`); 09's `$FE`/`$FF` escapes are not built.
const ONE_BYTE_GLYPHS: usize = 253;

fn unsupported(what: &str) -> LowerError {
    LowerError::Unsupported {
        what: what.into(),
        at: String::new(),
    }
}

/// Each literal piece's glyph numbers and the font in number order;
/// both empty for a program with no text.
pub(crate) fn number(
    literals: &Literals,
    code: &[ScriptCode],
) -> Result<(Vec<Vec<u8>>, Vec<char>), LowerError> {
    let mut count: HashMap<char, u32> = HashMap::new();
    for piece in &literals.pieces {
        for &c in piece {
            *count.entry(c).or_default() += 1;
        }
    }
    let descs = literals.descs.iter().flatten();
    if ops(code).any(|op| {
        has_piece(op, |p| {
            matches!(p, TextPiece::U8(_) | TextPiece::U16 { .. })
        })
    }) || descs.clone().any(|d| {
        matches!(
            d,
            DescPiece::U8 { .. }
                | DescPiece::U16 { .. }
                | DescPiece::CopyU8 { .. }
                | DescPiece::CopyU16 { .. }
        )
    }) {
        for d in '0'..='9' {
            count.entry(d).or_default();
        }
    }
    // A fixed-point hole's glyphs, whatever its format (patterns.md
    // Errata 241; ldh-gb textfixed.asm ▸ GlyphFixed).
    if ops(code).any(|op| {
        has_piece(op, |p| {
            matches!(p, TextPiece::Fixed { .. } | TextPiece::Int { .. })
        })
    }) || descs.clone().any(|d| {
        matches!(
            d,
            DescPiece::Fixed { .. }
                | DescPiece::CopyFixed { .. }
                | DescPiece::Int { .. }
                | DescPiece::CopyInt { .. }
        )
    }) {
        for c in ('0'..='9').chain(['-', '.', '+', ' ']) {
            count.entry(c).or_default();
        }
    }
    // A `clear`'s cells (patterns.md Errata 230).
    if ops(code).any(|op| matches!(op, Op::FillRows { .. })) {
        count.entry(' ').or_default();
    }
    // A right-aligned hole's padding (patterns.md Errata 41).
    if ops(code).any(|op| has_piece(op, |p| matches!(p, TextPiece::U16 { width, .. } if *width > 0)))
        || descs.clone().any(|d| {
            matches!(d, DescPiece::U16 { width, .. } | DescPiece::CopyU16 { width, .. } if *width > 0)
        })
    {
        count.entry(' ').or_default();
    }
    let mut font: Vec<(char, u32)> = count.into_iter().collect();
    font.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    if font.len() > ONE_BYTE_GLYPHS {
        return Err(unsupported(
            "more than 253 glyphs in the game font (09's two-byte escapes are not built)",
        ));
    }
    let font: Vec<char> = font.into_iter().map(|(c, _)| c).collect();
    let number: HashMap<char, u8> = font
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, FIRST_GLYPH + i as u8))
        .collect();
    let texts = literals
        .pieces
        .iter()
        .map(|p| p.iter().map(|c| number[c]).collect())
        .collect();
    Ok((texts, font))
}

/// Whether `op` formats a text with a piece `f` names (a `text`'s or a
/// `say`'s).
fn has_piece(op: &Op, f: impl Fn(&TextPiece) -> bool) -> bool {
    op.text_pieces().is_some_and(|ps| ps.iter().any(f))
}

fn ops(code: &[ScriptCode]) -> impl Iterator<Item = &Op> {
    code.iter().flat_map(|c| &c.blocks).flat_map(|b| &b.ops)
}

/// The write queue, when any script writes or `draws` (sprites, whose
/// frame's publication carries the shadow OAM, 06 ▸ Interrupts step 2; a
/// camera, whose publication carries SCX and SCY; a scene's map, drawn at
/// the display-off scene start the queue's layer stands in for, 04 §7 ▸
/// Scene start), its bytes added to `symbols` from `end` on; returns it
/// and the new end.
pub(crate) fn queue(
    code: &[ScriptCode],
    profile: &Profile,
    symbols: &mut Vec<Symbol>,
    end: u16,
    draws: bool,
) -> Result<(Option<WriteQueue>, u16), LowerError> {
    if !draws
        && !ops(code).any(|op| {
            matches!(
                op,
                Op::Text { .. } | Op::TextWaitStart(_) | Op::FillRows { .. } | Op::Blit { .. }
            )
        })
    {
        return Ok((None, end));
    }
    let page = profile.ram_page;
    let wram = profile.wram;
    // The emitter keeps a section on one side of WRAM's second 4 KB
    // (rgblink's WRAM0 and WRAMX), so the queue does not cross it.
    let half = wram.start() + wram.len() / 2;
    let mut at = u32::from(end).div_ceil(u32::from(page)) * u32::from(page);
    // The visible lane's ring, the profile's (ldh-target's QueueRing,
    // which the interpreter places its records in too): ldh-gb keeps it
    // as a ring of whole records (queue.asm ▸ QFits), and an append that
    // finds it full waits for a drain (▸ QBlock), or, with the LCD off,
    // lands what it holds (▸ FlushPending).
    let ring = profile.write_budget.ring.bytes;
    let bytes = u32::from(ring) + u32::from(MAX_TEXT);
    if at < u32::from(half) && at + bytes > u32::from(half) {
        at = u32::from(half);
    }
    let new_end = at + bytes;
    if new_end + u32::from(profile.stack_bytes) > u32::from(wram.end()) + 1 {
        return Err(unsupported(
            "a program whose state and write queue overrun WRAM",
        ));
    }
    let at = at as u16;
    symbols.push(Symbol {
        name: "wQueue".into(),
        address: at,
        bytes: ring,
    });
    symbols.push(Symbol {
        name: "wTextBuf".into(),
        address: at + ring,
        bytes: MAX_TEXT,
    });
    let b = &profile.write_budget;
    Ok((
        Some(WriteQueue {
            budget: b.budget,
            entry: b.entry,
            header: b.group_header,
            page: b.page_bytes,
            max_text: MAX_TEXT,
            records: QueueRecords {
                header: b.ring.header,
                entry: b.ring.entry,
                column: b.ring.column,
                fill: b.ring.fill,
                fill_max: b.ring.fill_max,
                wrap: b.ring.wrap,
            },
        }),
        new_end as u16,
    ))
}
