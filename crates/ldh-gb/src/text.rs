//! K9, `Text` (patterns.md Errata 13), and what the write queue's
//! hardware layer (queue.asm) takes from the LIR: the profile's drain
//! figures as constants, each literal piece as its length and glyph
//! numbers, and the digits' glyphs for a `u8` hole.

use ldh_ir::lir::{
    BLANK_TILE, DescPiece, FIRST_GLYPH, FixedShow, Op, Program, TextCol, TextPiece, TextRun,
};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::load_byte;

/// The page queue.asm's `TextQueue` splits an entry at (`inc l` in the
/// copiers), which must be the profile's.
const PAGE: u32 = 256;

/// Literal piece `i`'s label.
pub(crate) fn lit_label(i: usize) -> String {
    format!("Glyphs{i}")
}

fn has_piece(p: &Program, u16_hole: bool) -> bool {
    let in_desc = p.text_descs.iter().flatten().any(|d| match d.shown() {
        DescPiece::U8 { .. } | DescPiece::CopyU8 { .. } => !u16_hole,
        DescPiece::U16 { .. } | DescPiece::CopyU16 { .. } => true,
        DescPiece::Fixed { .. } | DescPiece::CopyFixed { .. } => !u16_hole,
        _ => false,
    });
    in_desc
        || ops(p).any(|op| {
            op.text_pieces().is_some_and(|ps| {
                ps.iter().any(|x| match x {
                    TextPiece::U8(_) => !u16_hole,
                    TextPiece::U16 { .. } => true,
                    TextPiece::Fixed { .. } => !u16_hole,
                    TextPiece::Lit(_)
                    | TextPiece::Name { .. }
                    | TextPiece::Stored { .. }
                    | TextPiece::Int { .. }
                    | TextPiece::Remap { .. } => false,
                })
            })
        })
}

/// Every op of every script and routine.
pub(crate) fn ops(p: &Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

/// Whether a hole shows digits.
fn has_holes(p: &Program) -> bool {
    has_piece(p, false)
}

/// Whether a `u16` hole is shown (text16.asm).
pub(crate) fn has_u16_holes(p: &Program) -> bool {
    has_piece(p, true)
}

/// `TextU16`'s routine, embedded where a `u16` hole is shown.
pub(crate) const TEXT16: &str = include_str!("text16.asm");

/// `TextFixed`'s routine, embedded where a fixed-point hole is shown.
pub(crate) const TEXTFIXED: &str = include_str!("textfixed.asm");

/// Whether a fixed-point hole is shown (textfixed.asm).
pub(crate) fn has_fixed_holes(p: &Program) -> bool {
    p.text_descs
        .iter()
        .flatten()
        .map(DescPiece::shown)
        .any(|d| {
            matches!(
                d,
                DescPiece::Fixed { .. }
                    | DescPiece::CopyFixed { .. }
                    | DescPiece::Int { .. }
                    | DescPiece::CopyInt { .. }
            )
        })
        || ops(p).any(|op| {
            op.text_pieces().is_some_and(|ps| {
                ps.iter()
                    .any(|x| matches!(x, TextPiece::Fixed { .. } | TextPiece::Int { .. }))
            })
        })
}

/// Whether a fixed-point value's hole is shown, not an integer's alone
/// (textfixed.asm ▸ TextFixed reads `FixShortest`).
fn has_fx_holes(p: &Program) -> bool {
    p.text_descs
        .iter()
        .flatten()
        .map(DescPiece::shown)
        .any(|d| matches!(d, DescPiece::Fixed { .. } | DescPiece::CopyFixed { .. }))
        || ops(p).any(|op| {
            op.text_pieces()
                .is_some_and(|ps| ps.iter().any(|x| matches!(x, TextPiece::Fixed { .. })))
        })
}

/// Whether a stored template has an element piece (textstore.asm ▸ `.elem`).
fn has_elem_pieces(p: &Program) -> bool {
    p.text_descs
        .iter()
        .flatten()
        .any(|d| matches!(d, DescPiece::Elem { .. }))
}

/// Whether a stored template copies a text's glyphs (textstore.asm ▸
/// `.cglyphs`).
fn has_glyph_copies(p: &Program) -> bool {
    p.text_descs
        .iter()
        .flatten()
        .any(|d| matches!(d, DescPiece::CopyGlyphs { .. }))
}

/// A fixed-point format as textfixed.asm's kind and number.
pub(crate) fn fixed_format(show: FixedShow) -> (u8, u8) {
    match show {
        FixedShow::Bare => (0, 0),
        FixedShow::Places(n) => (1, n),
        FixedShow::Width(w) => (2, w),
        FixedShow::Zero(w) => (3, w),
        FixedShow::Plus => (4, 0),
    }
}

/// An integer format as textfixed.asm's kind and number (`Places` is not
/// an integer's: the lowering never builds it).
pub(crate) fn int_format(show: FixedShow) -> (u8, u8) {
    fixed_format(show)
}

/// The spec byte of a stored integer's descriptor: its bytes, `$40` for
/// an integer and `$80` when it is signed (textstore.asm).
pub(crate) fn int_spec(ty: ldh_tables::Scalar) -> u8 {
    ty.bytes() as u8 | 0x40 | if ty.signed() { 0x80 } else { 0 }
}

/// The constants queue.asm reads, before the hardware layer.
pub fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let Some(q) = &p.queue else {
        return Ok(());
    };
    let byte = |what: &str, v: u32| {
        u8::try_from(v)
            .map_err(|_| EmitError::NoRow(format!("a drain figure {what} = {v} past a byte")))
    };
    let budget = byte("B", q.budget)?;
    let entry = byte("E", q.entry)?;
    let header = byte("H", q.header)?;
    if q.page != PAGE {
        return Err(EmitError::NoRow(format!(
            "an entry split at a page of {}",
            q.page
        )));
    }
    if u32::from(q.max_text) + q.entry > q.budget {
        return Err(EmitError::Lir(format!(
            "a {}-glyph text charged past B = {}",
            q.max_text, q.budget
        )));
    }
    let queue = p
        .memory
        .symbol("wQueue")
        .ok_or_else(|| EmitError::Lir("a write queue with no wQueue".into()))?;
    if p.memory
        .symbol("wTextBuf")
        .is_none_or(|t| t.bytes < q.max_text)
    {
        return Err(EmitError::Lir(
            "no wTextBuf of the queue's longest text".into(),
        ));
    }
    a.op("DEF QUEUE EQU 1");
    a.op(format!("DEF DRAIN_B EQU {budget}"));
    a.op(format!("DEF DRAIN_E EQU {entry}"));
    a.op(format!("DEF GROUP_CHARGE EQU {header}"));
    a.op(format!("DEF TEXT_MAX EQU {}", q.max_text));
    // The ring's record sizes, which queue.asm's layouts assert.
    let r = q.records;
    a.op(format!("DEF REC_HEADER EQU {}", r.header));
    a.op(format!("DEF REC_ENTRY EQU {}", r.entry));
    a.op(format!("DEF REC_COLUMN EQU {}", r.column));
    a.op(format!("DEF REC_FILL EQU {}", r.fill));
    a.op(format!("DEF FILL_MAX EQU {}", r.fill_max));
    a.op(format!("DEF REC_WRAP EQU {}", r.wrap));
    a.op(format!(
        "DEF QUEUE_END EQU {}",
        hex(queue.address + queue.bytes)
    ));
    if has_holes(p) {
        a.op("DEF TEXT_U8 EQU 1");
    }
    if has_fixed_holes(p) {
        a.op("DEF TEXT_FIXED EQU 1");
    }
    if has_fx_holes(p) {
        a.op("DEF TEXT_FX EQU 1");
    }
    if has_elem_pieces(p) {
        a.op("DEF TEXT_ELEM EQU 1");
    }
    if has_glyph_copies(p) {
        a.op("DEF TEXT_GLYPHS EQU 1");
    }
    if has_u16_holes(p) {
        a.op("DEF TEXT_U16 EQU 1");
        // A right-aligned hole's padding: the font's space, else the
        // blank tile.
        let space = p
            .font
            .iter()
            .position(|&c| c == ' ')
            .map_or_else(|| usize::from(BLANK_TILE), |n| usize::from(FIRST_GLYPH) + n);
        a.op(format!("DEF GLYPH_SPACE EQU {space}"));
    }
    Ok(())
}

/// Each literal piece, and the digits' glyphs where a hole shows them.
pub fn data(a: &mut Asm, p: &Program, file: &str) {
    if p.texts.is_empty() && !has_holes(p) && !has_fixed_holes(p) {
        return;
    }
    a.section(file, 1, "text", "ROM0");
    for (i, t) in p.texts.iter().enumerate() {
        a.label(format!("{}:", lit_label(i)));
        let bytes: Vec<String> = std::iter::once(t.len())
            .chain(t.iter().map(|&g| usize::from(g)))
            .map(|b| b.to_string())
            .collect();
        a.op(format!("db {}", bytes.join(", ")));
    }
    if has_holes(p) {
        let digits: Vec<String> = ('0'..='9')
            .map(|d| {
                p.font.iter().position(|&c| c == d).map_or_else(
                    || BLANK_TILE.to_string(),
                    |n| (usize::from(FIRST_GLYPH) + n).to_string(),
                )
            })
            .collect();
        a.label("GlyphDigits:");
        a.op(format!("db {}", digits.join(", ")));
    }
    if has_fixed_holes(p) {
        // textfixed.asm's codes: the digits, `-`, `.`, `+`, ` `.
        let glyphs: Vec<String> = ('0'..='9')
            .chain(['-', '.', '+', ' '])
            .map(|d| {
                p.font.iter().position(|&c| c == d).map_or_else(
                    || BLANK_TILE.to_string(),
                    |n| (usize::from(FIRST_GLYPH) + n).to_string(),
                )
            })
            .collect();
        a.label("GlyphFixed:");
        a.op(format!("db {}", glyphs.join(", ")));
    }
    // The fewest places that read back, by the fraction's byte: a bare
    // fixed-point hole's alone, so a program whose holes are integers
    // keeps none in ROM0 (txt68).
    if has_fx_holes(p) {
        a.label("FixShortest:");
        for row in (0..256i64).collect::<Vec<_>>().chunks(32) {
            let places: Vec<String> = row
                .iter()
                .map(|&f| ldh_tables::shortest_places(f).to_string())
                .collect();
            a.op(format!("db {}", places.join(", ")));
        }
    }
}

/// K9: the pieces into `wTextBuf`, then one queued write from `address`.
pub fn text(
    a: &mut Asm,
    p: &Program,
    address: u16,
    pieces: &[TextPiece],
    allow_tear: bool,
    run: Option<&TextRun>,
) -> Result<(), EmitError> {
    if allow_tear {
        a.op("call TearOptIn");
    }
    format(a, p, pieces, None)?;
    match run {
        None => {
            a.op(format!("ld bc, {}", hex(address)));
            a.op("call TextQueue");
        }
        Some(run) => place(a, address, run)?,
    }
    Ok(())
}

/// The pieces into `wTextBuf`, or into the buffer at `into`, ending at
/// `hTextPtr`.
pub fn format(
    a: &mut Asm,
    p: &Program,
    pieces: &[TextPiece],
    into: Option<u16>,
) -> Result<(), EmitError> {
    match into {
        None => a.op("call TextStart"),
        Some(buf) => {
            a.op(format!("ld a, LOW({})", hex(buf)));
            a.op("ldh [hTextPtr], a");
            a.op(format!("ld a, HIGH({})", hex(buf)));
            a.op("ldh [hTextPtr + 1], a");
        }
    }
    let base = into.map_or_else(|| "wTextBuf".to_owned(), hex);
    let max = p.queue.as_ref().map_or(0, |q| u32::from(q.max_text));
    pieces_at(a, p, pieces, &base, max)
}

/// `pieces` into the buffer at `base`, `hTextPtr` there already. The
/// pieces after the first stored text go first, are parked at the buffer's
/// end and slid back after it (textstore.asm ▸ TextPark), so the stored
/// text stops only where the text as a whole would pass `max`: the pieces
/// after it count as shown, not at their widest, and a text of up to
/// `max` glyphs is drawn whole, as the interpreter draws it (question
/// 862 (b); review rv178 F2).
fn pieces_at(
    a: &mut Asm,
    p: &Program,
    pieces: &[TextPiece],
    base: &str,
    max: u32,
) -> Result<(), EmitError> {
    // A remap reads every glyph before it, a stored text's included, so it
    // runs once they are all in place, never parked with the tail.
    if let [rest @ .., remap @ TextPiece::Remap { .. }] = pieces
        && rest.iter().any(|x| matches!(x, TextPiece::Stored { .. }))
    {
        pieces_at(a, p, rest, base, max)?;
        return piece(a, p, remap, base);
    }
    let Some(k) = pieces
        .iter()
        .position(|x| matches!(x, TextPiece::Stored { .. }))
    else {
        return pieces.iter().try_for_each(|x| piece(a, p, x, base));
    };
    let (head, tail) = (&pieces[..k], &pieces[k + 1..]);
    if tail.is_empty() {
        head.iter().try_for_each(|x| piece(a, p, x, base))?;
        a.op(format!("ld hl, {base} + {max}"));
        a.op("ld a, l");
        a.op("ldh [hTextEnd], a");
        a.op("ld a, h");
        a.op("ldh [hTextEnd + 1], a");
    } else {
        pieces_at(a, p, tail, base, max)?;
        a.op(format!("ld hl, {base}"));
        a.op("call TextPark");
        head.iter().try_for_each(|x| piece(a, p, x, base))?;
        a.op(format!("ld hl, {base}"));
        a.op("call TextSetEnd");
    }
    piece(a, p, &pieces[k], base)?;
    if !tail.is_empty() {
        a.op(format!("ld hl, {base}"));
        a.op("call TextUnpark");
    }
    Ok(())
}

/// One piece's glyphs at `hTextPtr`, in the buffer at `base`.
fn piece(a: &mut Asm, p: &Program, piece: &TextPiece, base: &str) -> Result<(), EmitError> {
    match piece {
        TextPiece::Remap { run } => {
            if p.fonts
                .get(usize::from(*run))
                .is_none_or(|r| r.remap.is_empty())
            {
                return Err(EmitError::Lir(format!(
                    "a remap into font run {run}, which has none"
                )));
            }
            // DE is the owner's base, which every text routine keeps
            // (queue.asm ▸ TextLit; review rv199 F1).
            a.op("push de");
            a.op(format!("ld hl, {base}"));
            a.op(format!("ld de, {}", crate::fonts::remap_label(*run)));
            a.op("call TextRemap");
            a.op("pop de");
        }
        TextPiece::Lit(i) => {
            let glyphs = p
                .texts
                .get(*i)
                .ok_or_else(|| EmitError::Lir(format!("no text literal {i}")))?;
            if glyphs.len() > 255 {
                return Err(EmitError::Lir(format!("a {}-glyph literal", glyphs.len())));
            }
            a.op(format!("ld hl, {}", lit_label(*i)));
            a.op("call TextLit");
        }
        TextPiece::U8(o) => {
            load_byte(a, o, 0);
            a.op("call TextU8");
        }
        TextPiece::U16 { value, width } => {
            load_byte(a, value, 1);
            a.op("ld b, a");
            load_byte(a, value, 0);
            a.op("ld c, a");
            a.op(format!("ld a, {width}"));
            a.op("call TextU16");
        }
        TextPiece::Name { value, names } => {
            a.op(format!(
                "ld bc, {}",
                crate::text_store::names_label(p, names)?
            ));
            load_byte(a, value, 0);
            a.op("call TextName");
        }
        TextPiece::Stored { address } => {
            a.op(format!("ld hl, {}", hex(*address)));
            a.op("call TextShowTop");
        }
        TextPiece::Int { value, show } => {
            let bytes = value.ty().bytes() as u16;
            for i in 0..bytes {
                load_byte(a, value, i);
                a.op(format!("ldh [hFixRaw + {i}], a"));
            }
            if bytes < 4 {
                // Its sign (or 0) through the fourth byte.
                if value.ty().signed() {
                    a.op("add a");
                    a.op("sbc a");
                } else {
                    a.op("xor a");
                }
                for i in bytes..4 {
                    a.op(format!("ldh [hFixRaw + {i}], a"));
                }
            }
            let (kind, n) = int_format(*show);
            a.op(format!("ld bc, {}", u16::from(kind) << 8 | u16::from(n)));
            a.op(format!("ld a, {}", u8::from(value.ty().signed())));
            a.op("call TextInt");
        }
        TextPiece::Fixed { value, show } => {
            let bytes = value.ty().bytes() as u16;
            for i in 0..bytes {
                load_byte(a, value, i);
                a.op(format!("ldh [hFixRaw + {i}], a"));
            }
            if bytes == 2 {
                // Its sign through the third byte.
                a.op("add a");
                a.op("sbc a");
                a.op("ldh [hFixRaw + 2], a");
            }
            let (kind, n) = fixed_format(*show);
            a.op(format!("ld bc, {}", u16::from(kind) << 8 | u16::from(n)));
            a.op("call TextFixed");
        }
    }
    Ok(())
}

/// A text at a column and a row known when it runs (textplace.asm).
fn place(a: &mut Asm, base: u16, run: &TextRun) -> Result<(), EmitError> {
    if base & 0xFF != 0 {
        return Err(EmitError::Lir(format!(
            "a text placed at run time on a map at {}",
            hex(base)
        )));
    }
    load_byte(a, &run.row, 0);
    match &run.col {
        TextCol::At(col) => {
            // The row waits in B, not on the stack: a column that is an
            // owner's field inside a `for` reads through the saved base on
            // the stack (code.rs ▸ saved_hl). load_byte keeps B and C.
            a.op("ld b, a");
            load_byte(a, col, 0);
            a.op("ld c, a");
            a.op(format!("ld hl, {}", hex(base | u16::from(run.first_row))));
            a.op(format!("ld a, {}", run.rows));
            a.op("call TextQueueAt");
        }
        TextCol::Center { width } => {
            a.op("ld b, a");
            a.op(format!("ld c, {width}"));
            a.op(format!("ld h, {}", hex(base >> 8)));
            a.op("call TextQueueCenter");
        }
    }
    Ok(())
}

/// textplace.asm, embedded where a text is placed at run time.
pub(crate) const TEXTPLACE: &str = include_str!("textplace.asm");

/// Whether some text is placed at run time.
pub(crate) fn has_placed(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::Text { run: Some(_), .. }))
}
