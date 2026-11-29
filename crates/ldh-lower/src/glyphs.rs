//! The fonts' numbering and the write queue's bytes, once every script is
//! lowered. Numbering (09 ▸ Subsetting and numbering): the glyphs the
//! program's literals use, most-used first by how often they occur, each
//! literal counted once, ties by code point; a glyph only a `u8` hole
//! shows (a decimal digit) occurs in no literal, so it counts 0 and comes
//! after them (a reading of 09, which names only literals).
//! Numbers start at 1: tile 0 stays blank for the background map's
//! never-written cells (06 ▸ Memory layout ▸ VRAM). The game font's
//! glyphs come first, so a program in no declared font numbers as before;
//! each declared font's follow, numbered by the same rule among
//! themselves, its holes' glyphs counting 0 (09 Revision 1040), so every
//! glyph on the screen is its own tile.
//! The queue (06 ▸ Memory layout) is placed past the scene union, on a
//! page, with the text buffer K9's pieces are copied into behind it.

use std::collections::{BTreeSet, HashMap};

use ldh_ir::lir::{
    BLANK_TILE, DescPiece, FIRST_GLYPH, FontRun, HOLE_GLYPHS, Op, QueueRecords, Symbol, Term,
    TextPiece, WriteQueue,
};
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

/// The program's glyphs numbered: all empty for a program with no text.
pub(crate) struct Numbered {
    /// Each literal piece's glyph numbers.
    pub texts: Vec<Vec<u8>>,
    /// Every font's glyphs in number order.
    pub font: Vec<char>,
    /// Each font's run of them, the game font's first; none when the
    /// program draws in no declared font and its game font is the built-in
    /// one. The host's art fills their tiles ([`tiles`]).
    pub runs: Vec<FontRun>,
}

/// The program's glyphs numbered; `game` is the declared game font's
/// name, `declared` each other declared font's, as the literals number
/// them.
pub(crate) fn number(
    literals: &Literals,
    code: &[ScriptCode],
    game: Option<&str>,
    declared: &[String],
) -> Result<Numbered, LowerError> {
    let fonts = 1 + literals.declared.len();
    let mut counts: Vec<HashMap<char, u32>> = vec![HashMap::new(); fonts];
    // NUL is the blank (sav::BLANK_GLYPH): it draws tile 0 and is never
    // numbered, so no glyph shares the blank's save code (review rv226
    // F7).
    for (piece, &f) in literals.pieces.iter().zip(&literals.piece_fonts) {
        for &c in piece {
            if c != '\0' {
                *counts[f].entry(c).or_default() += 1;
            }
        }
    }
    for (k, extra) in literals.extra.iter().enumerate() {
        for &c in extra {
            if c != '\0' {
                counts[k + 1].entry(c).or_default();
            }
        }
    }
    // A declared font a stored text is shown in holds every glyph one can
    // show, counting 0 as a hole's do (text.rs ▸ declared_holes).
    let stored = stored_glyphs(literals);
    for &k in &literals.stored_in {
        for &c in &stored {
            if c != '\0' {
                counts[k].entry(c).or_default();
            }
        }
    }
    let mut count = std::mem::take(&mut counts[0]);
    let descs = literals.descs.iter().flatten().map(DescPiece::shown);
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
        for c in HOLE_GLYPHS {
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
    counts[0] = count;
    let mut font: Vec<char> = Vec::new();
    let mut runs: Vec<FontRun> = Vec::with_capacity(fonts);
    let mut number: Vec<HashMap<char, u8>> = Vec::with_capacity(fonts);
    for (k, count) in counts.into_iter().enumerate() {
        let mut glyphs: Vec<(char, u32)> = count.into_iter().collect();
        glyphs.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
        let first = font.len();
        if first + glyphs.len() > ONE_BYTE_GLYPHS {
            return Err(unsupported(
                "more than 253 glyphs in the program's fonts (09's two-byte escapes are not built)",
            ));
        }
        number.push(
            glyphs
                .iter()
                .enumerate()
                .map(|(i, &(c, _))| (c, FIRST_GLYPH + (first + i) as u8))
                .collect(),
        );
        font.extend(glyphs.iter().map(|&(c, _)| c));
        runs.push(FontRun {
            font: if k == 0 {
                game.map(str::to_owned)
            } else {
                Some(declared[k - 1].clone())
            },
            first: u16::from(FIRST_GLYPH) + first as u16,
            len: glyphs.len() as u16,
            tiles: Vec::new(),
            remap: Vec::new(),
        });
    }
    for (k, extra) in literals.extra.iter().enumerate() {
        let mut remap: Vec<(u8, u8)> = HOLE_GLYPHS
            .iter()
            .filter(|c| extra.contains(c))
            .filter_map(|c| Some((*number[0].get(c)?, number[k + 1][c])))
            .collect();
        // A stored text's glyphs, from the game font's numbers its literal
        // runs and holes hold, in the game font's order.
        if literals.stored_in.contains(&(k + 1)) {
            let mut more: Vec<(u8, u8)> = stored
                .iter()
                .filter_map(|c| Some((*number[0].get(c)?, number[k + 1][c])))
                .filter(|p| !remap.contains(p))
                .collect();
            more.sort_unstable();
            remap.extend(more);
        }
        runs[k + 1].remap = remap;
    }
    // A program that draws nothing in any font has no run to load.
    if fonts == 1 && game.is_none() && font.is_empty() {
        runs.clear();
    }
    let texts = literals
        .pieces
        .iter()
        .zip(&literals.piece_fonts)
        .map(|(p, &f)| {
            p.iter()
                .map(|c| if *c == '\0' { BLANK_TILE } else { number[f][c] })
                .collect()
        })
        .collect();
    Ok(Numbered { texts, font, runs })
}

/// Every glyph a stored text can show: its descriptors' literal runs and
/// names, and the glyphs their holes write (the game font's, which
/// [`number`] gives them too).
fn stored_glyphs(literals: &Literals) -> BTreeSet<char> {
    let mut out = BTreeSet::new();
    for d in literals.descs.iter().flatten().map(DescPiece::shown) {
        match d {
            DescPiece::Lit(l) => out.extend(literals.pieces[*l].iter().copied()),
            DescPiece::Name { names, .. } | DescPiece::CopyName { names, .. } => {
                for &n in names {
                    out.extend(literals.pieces[n].iter().copied());
                }
            }
            DescPiece::U8 { .. } | DescPiece::CopyU8 { .. } => out.extend('0'..='9'),
            DescPiece::U16 { width, .. } | DescPiece::CopyU16 { width, .. } => {
                out.extend('0'..='9');
                if *width > 0 {
                    out.insert(' ');
                }
            }
            DescPiece::Fixed { .. }
            | DescPiece::CopyFixed { .. }
            | DescPiece::Int { .. }
            | DescPiece::CopyInt { .. } => out.extend(HOLE_GLYPHS),
            // Another text's glyphs, which its own descriptor holds.
            DescPiece::Text { .. } | DescPiece::CopyGlyphs { .. } | DescPiece::Elem { .. } => {}
        }
    }
    out
}

/// ldh-std's built-in font as the host's art would hold it: the game font
/// of a program whose `game` names no `font:` (04 ▸ Which font).
fn builtin() -> ldh_ir::lir::FontArt {
    ldh_ir::lir::FontArt {
        name: ldh_std::font::NAME.to_owned(),
        glyphs: ldh_std::font::glyphs()
            .map(|(c, rows)| ldh_ir::lir::FontArtGlyph {
                key: c.to_string(),
                width: 8,
                rows,
            })
            .collect(),
    }
}

/// Each run's tiles from the host's art (`fonts`, by declaration name),
/// the game font's from ldh-std when it is the built-in one: 16 bytes a
/// glyph, a row's ink in both bit planes, a glyph the art lacks blank. A
/// declared font's run with no art keeps none.
pub(crate) fn tiles(runs: &mut [FontRun], font: &[char], fonts: &[ldh_ir::lir::FontArt]) {
    let built_in = builtin();
    for run in runs {
        let Some(art) = (match &run.font {
            Some(n) => fonts.iter().find(|f| &f.name == n),
            None => Some(&built_in),
        }) else {
            continue;
        };
        let start = usize::from(run.first) - usize::from(FIRST_GLYPH);
        for &c in &font[start..start + usize::from(run.len)] {
            let mut key = [0u8; 4];
            let key = c.encode_utf8(&mut key);
            let rows = art
                .glyphs
                .iter()
                .find(|g| g.key == *key)
                .map_or([0; 8], |g| g.rows);
            run.tiles.extend(rows.iter().flat_map(|&r| [r, r]));
        }
        if run.font.is_none() {
            // The glyphs the built-in font lacks, last in the run, are not
            // loaded: a blank tile each is 16 bytes of ROM0, and a text
            // in another font's box (a CJK picked say) numbers hundreds
            // with nothing of the built-in font to show (var_rom0.rs).
            let lacked = font[start..start + usize::from(run.len)]
                .iter()
                .rev()
                .take_while(|&&c| !ldh_std::font::has(c))
                .count();
            run.tiles.truncate(run.tiles.len() - 16 * lacked);
        }
    }
}

/// Whether `op` formats a text with a piece `f` names (a `text`'s or a
/// `say`'s).
fn has_piece(op: &Op, f: impl Fn(&TextPiece) -> bool) -> bool {
    op.text_pieces().is_some_and(|ps| ps.iter().any(f))
}

fn ops(code: &[ScriptCode]) -> impl Iterator<Item = &Op> {
    code.iter().flat_map(|c| &c.blocks).flat_map(|b| &b.ops)
}

/// The write queue, when any script writes, arms a cut or `draws` (sprites, whose
/// frame's publication carries the shadow OAM, 06 ▸ Interrupts step 2; a
/// camera, whose publication carries SCX and SCY; a scene's map, drawn at
/// the display-off scene start the queue's layer stands in for, 04 §7 ▸
/// Scene start), its bytes added to `symbols` from `end` on; returns it
/// and the new end. A program whose saved set holds text links it too:
/// its save code shows a stored value a wide text place holds
/// (question 996 (a); textstore.asm's TextShowTop, whose words the queue
/// carries).
pub(crate) fn queue(
    code: &[ScriptCode],
    profile: &Profile,
    symbols: &mut Vec<Symbol>,
    end: u16,
    draws: bool,
    saved_text: bool,
) -> Result<(Option<WriteQueue>, u16), LowerError> {
    // A cut's arming and its between-ticks path are the queue's layer's
    // (ldh-gb cuts.rs), in a program that draws nothing too.
    let cuts = code
        .iter()
        .flat_map(|c| &c.blocks)
        .any(|b| matches!(b.term, Term::WaitBetween { .. }));
    if !draws
        && !cuts
        && !saved_text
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
    let at = u32::from(end).div_ceil(u32::from(page)) * u32::from(page);
    // The visible lane's ring, the profile's (ldh-target's QueueRing,
    // which the interpreter places its records in too): ldh-gb keeps it
    // as a ring of whole records (queue.asm ▸ QFits), and an append that
    // finds it full waits for a drain (▸ QBlock), or, with the LCD off,
    // lands what it holds (▸ FlushPending).
    let ring = profile.write_budget.ring.bytes;
    let bytes = u32::from(ring) + u32::from(MAX_TEXT);
    let at = crate::statics::off_half(at, bytes, half);
    let new_end = at + bytes;
    if new_end + u32::from(profile.stack_bytes) > u32::from(wram.end()) + 1 {
        return Err(crate::overrun::error(
            crate::overrun::Failed {
                what: "a program whose state and write queue overrun WRAM",
                region: "write queue",
                need: bytes,
                start: at,
                end: u32::from(end),
                symbols,
                at: String::new(),
            },
            profile,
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
            stream_limit: b.stream_limit,
            part_charge: b.part_charge,
            parts_limit: b.parts_limit,
            page: b.page_bytes,
            max_text: MAX_TEXT,
            records: QueueRecords {
                header: b.ring.header,
                entry: b.ring.entry,
                column: b.ring.column,
                unit: b.ring.unit,
                fill: b.ring.fill,
                fill_max: b.ring.fill_max,
                wrap: b.ring.wrap,
            },
        }),
        new_end as u16,
    ))
}
