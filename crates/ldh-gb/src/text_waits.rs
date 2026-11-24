//! The built-in text waits on the ROM (textwait.asm; patterns.md Errata
//! 111): `TEXT_WAITS` and the scratch block's addresses, each site's
//! descriptor in ROM, with the code that steps it, `TextMarks` (which sets
//! the marks of a tick's writes as it publishes), and the start and step
//! ops. A program with no text wait emits none of it.

use ldh_ir::lir::{
    DynSay, MenuWait, Op, Operand, Program, SayWait, StoredSay, TEXT_WAIT_STATE, TextPiece,
    TextWait, TextWaitRun,
};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::store_byte;
use crate::text::lit_label;

/// The engine's assembly.
pub(crate) const TEXTWAIT: &str = include_str!("textwait.asm");
/// The variable-font typer, in a program with a say in one.
pub(crate) const TEXTVAR: &str = include_str!("textvar.asm");

/// textwait.asm's scratch block, before the sites' states: its copy of the
/// state it steps (20 bytes), then the descriptor's, the menu's and the
/// state's pointers and the next letter's source.
const CUR: u16 = 0;
const DESC: u16 = 20;
const MENU: u16 = 22;
const STATE: u16 = 24;
const SRC: u16 = 26;
/// The line breaker's variables (textwait.asm ▸ TWW_N), twelve bytes.
const WRAP: u16 = 28;

/// The palettes' shadow for an `await fade`'s shift (fade.asm ▸
/// FadePalettes).
const SHADES: [u8; 4] = [0xE4, 0x90, 0x40, 0x00];

pub(crate) fn any(p: &Program) -> bool {
    ldh_ir::lir::Kernel::TextWait.linked(p)
}

/// Whether some say types in a variable font (textvar.asm).
pub(crate) fn types_var(p: &Program) -> bool {
    p.text_waits
        .iter()
        .any(|w| matches!(w.run, TextWaitRun::VarSay(_)))
}

/// Whether some say wraps at run time (textwait.asm's line breaker).
fn wraps(p: &Program) -> bool {
    p.text_waits.iter().any(|w| dynamic(w).is_some())
}

fn dynamic(w: &TextWait) -> Option<&DynSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.dynamic.as_deref(),
        TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
    }
}

/// `TEXT_WAITS` and the scratch block's addresses, before the hardware
/// layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir("a text wait with no write queue".into()));
    }
    let base = p
        .memory
        .symbol("wTextWaits")
        .ok_or_else(|| EmitError::Lir("text waits with no wTextWaits".into()))?
        .address;
    a.op("DEF TEXT_WAITS EQU 1");
    for (name, off) in [
        ("wTwCur", CUR),
        ("wTwDesc", DESC),
        ("wTwMenu", MENU),
        ("wTwState", STATE),
        ("wTwSrc", SRC),
        ("wTwWrap", WRAP),
    ] {
        a.op(format!("DEF {name} EQU {}", hex(base + off)));
    }
    if wraps(p) {
        a.op("DEF TEXT_WRAP EQU 1");
    }
    if types_var(p) {
        // Where the lowering left it (ldh_ir::lir::var_type_address).
        let waits = p.memory.symbol("wTextWaits").expect("found above");
        let block = ldh_ir::lir::var_type_address(waits.address, waits.bytes);
        let owned = p
            .owned
            .ok_or_else(|| EmitError::Lir("a variable font's say with no owned tiles".into()))?;
        a.op("DEF TEXT_VAR EQU 1");
        a.op(format!("DEF wVarType EQU {}", hex(block)));
        a.op(format!("DEF VT_OWNED EQU {}", owned.first));
        a.op(format!(
            "DEF VT_STEP_LETTERS EQU {}",
            ldh_ir::lir::VAR_STEP_LETTERS
        ));
    }
    Ok(())
}

/// [`ldh_ir::lir::Op::TextWaitFormat`]: the say's text formatted, as K9's
/// pieces are, and kept in its buffer for the steps to wrap.
pub(crate) fn format(
    a: &mut Asm,
    p: &Program,
    site: usize,
    pieces: &[TextPiece],
) -> Result<(), EmitError> {
    let Some(d) = dynamic(wait(p, site)?) else {
        return Err(EmitError::Lir(format!(
            "a format of site {site}, which wraps at compile time"
        )));
    };
    // The pieces go straight into the buffer; the text's glyphs are how
    // far they got, and its first page starts at the first.
    crate::text::format(a, p, pieces, Some(d.buf))?;
    a.op("ldh a, [hTextPtr]");
    a.op(format!("sub LOW({})", hex(d.buf)));
    a.op(format!("ld [{}], a", hex(d.block)));
    a.op("xor a");
    a.op(format!("ld [{}], a", hex(d.block + 1)));
    Ok(())
}

/// [`ldh_ir::lir::Op::TextWaitStart`].
pub(crate) fn start(a: &mut Asm, p: &Program, site: usize) -> Result<(), EmitError> {
    let w = wait(p, site)?;
    match stored(w) {
        // The pages of the descriptor the text holds now, kept for the
        // steps (patterns.md Errata 213).
        Some(st) => {
            a.op(format!("ld a, [{}]", hex(st.text)));
            a.op("ld l, a");
            a.op(format!("ld a, [{}]", hex(st.text + 1)));
            a.op("ld h, a");
            a.op("add hl, hl");
            a.op(format!("ld bc, TwSel{site}"));
            a.op("add hl, bc");
            a.op("ld a, [hl+]");
            a.op("ld h, [hl]");
            a.op("ld l, a");
            a.op(format!("ld [{}], a", hex(st.latch)));
            a.op("ld a, h");
            a.op(format!("ld [{}], a", hex(st.latch + 1)));
        }
        None => match crate::targets::of(w) {
            Some((_, t)) => crate::targets::open(a, site, t),
            None => a.op(format!("ld hl, TwDesc{site}")),
        },
    }
    a.op(format!("ld bc, {}", hex(w.state)));
    a.op("call TwStart");
    Ok(())
}

fn stored(w: &TextWait) -> Option<&StoredSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.stored.as_ref(),
        TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
    }
}

/// HL = the site's descriptor: its own, or a stored say's kept one.
fn desc(a: &mut Asm, w: &TextWait, site: usize) {
    match stored(w) {
        Some(st) => {
            a.op(format!("ld a, [{}]", hex(st.latch)));
            a.op("ld l, a");
            a.op(format!("ld a, [{}]", hex(st.latch + 1)));
            a.op("ld h, a");
        }
        None => match crate::targets::of(w) {
            Some((_, t)) => a.op(format!("ld hl, {}", hex(t.block))),
            None => a.op(format!("ld hl, TwDesc{site}")),
        },
    }
}

/// [`ldh_ir::lir::Op::TextWaitStep`]: `done` = 1 when the wait ended.
pub(crate) fn step(a: &mut Asm, p: &Program, site: usize, done: &Operand) -> Result<(), EmitError> {
    let w = wait(p, site)?;
    desc(a, w, site);
    a.op(format!("ld bc, {}", hex(w.state)));
    a.op("call TwStep");
    store_byte(a, done, 0)
}

/// The state's bytes holding a menu's result (textwait.asm's `TW_TAG`
/// and `TW_INDEX`).
pub(crate) const TW_TAG: u16 = 18;
pub(crate) const TW_INDEX: u16 = 19;

/// [`ldh_ir::lir::Op::TextWaitResult`]: the ended menu's `Choice`, from
/// the site's state, where the step copied it back (`TwLeave`).
pub(crate) fn result(
    a: &mut Asm,
    p: &Program,
    site: usize,
    tag: &Operand,
    index: &Operand,
) -> Result<(), EmitError> {
    let w = wait(p, site)?;
    a.op(format!("ld a, [{}]", hex(w.state + TW_TAG)));
    store_byte(a, tag, 0)?;
    match crate::targets::of(w) {
        Some((_, t)) => crate::targets::pick_entry(a, w.state, t),
        None => a.op(format!("ld a, [{}]", hex(w.state + TW_INDEX))),
    }
    store_byte(a, index, 0)
}

/// [`ldh_ir::lir::Op::Shade`]: the palettes' shadow for this tick's frame.
pub(crate) fn shade(a: &mut Asm, s: u8) -> Result<(), EmitError> {
    let pal = SHADES
        .get(usize::from(s))
        .ok_or_else(|| EmitError::Lir(format!("a shade of {s}")))?;
    a.op(format!("ld a, ${pal:02X}"));
    a.op("ldh [hPal], a");
    Ok(())
}

fn wait(p: &Program, site: usize) -> Result<&TextWait, EmitError> {
    p.text_waits
        .get(site)
        .ok_or_else(|| EmitError::Lir(format!("no text wait {site}")))
}

/// The code body whose ops start and step site `i`, for each site:
/// script `sid` is body `sid`, routine `ri` body `scripts + ri`; None for
/// a site that no body or more than one holds, whose descriptor stays in
/// ROM0.
pub(crate) fn homes(p: &Program) -> Vec<Option<usize>> {
    let mut homes: Vec<Option<Option<usize>>> = vec![None; p.text_waits.len()];
    let bodies = (p.scripts.iter().map(|s| &s.blocks)).chain(p.routines.iter().map(|r| &r.blocks));
    for (body, blocks) in bodies.enumerate() {
        for op in blocks.iter().flat_map(|b| &b.ops) {
            let (Op::TextWaitStart(site) | Op::TextWaitStep { site, .. }) = op else {
                continue;
            };
            if let Some(h) = homes.get_mut(*site) {
                *h = match *h {
                    None => Some(Some(body)),
                    Some(Some(b)) if b == body => Some(Some(b)),
                    Some(_) => Some(None),
                };
            }
        }
    }
    homes.into_iter().map(Option::flatten).collect()
}

/// The descriptors of the sites body `body` starts and steps, in the
/// body's own section, so they go where its code goes (06 Revision 1235):
/// the body runs only with its bank mapped, and so do the steps it calls,
/// the only readers of a descriptor.
pub(crate) fn body_data(a: &mut Asm, p: &Program, homes: &[Option<usize>], body: usize) {
    for (i, &home) in homes.iter().enumerate() {
        if home == Some(body) {
            site(a, i, &p.text_waits[i]);
        }
    }
}

/// The descriptors of the sites no one body holds, `TextMarks`, the
/// variable fonts' glyph tables and the line breaker's tables.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "text waits", "ROM0");
    for (i, home) in homes(p).into_iter().enumerate() {
        if home.is_none() {
            site(a, i, &p.text_waits[i]);
        }
    }
    marks(a, p);
    if types_var(p) {
        crate::var_waits::var_fonts(a, p, file);
    }
    if wraps(p) {
        classes(a, p);
    }
}

/// Site `i`'s descriptor and the tables it points at.
fn site(a: &mut Asm, i: usize, w: &TextWait) {
    let tear = u8::from(w.allow_tear);
    match &w.run {
        TextWaitRun::Say(s) => match &s.stored {
            None => say(a, &format!("{i}"), tear, s),
            Some(st) => {
                let names: Vec<String> = (0..st.pages.len())
                    .map(|d| format!("TwDesc{i}_{d}"))
                    .collect();
                a.label(format!("TwSel{i}:"));
                a.op(format!("dw {}", names.join(", ")));
                for (d, pages) in st.pages.iter().enumerate() {
                    let one = SayWait {
                        pages: pages.clone(),
                        stored: None,
                        ..s.clone()
                    };
                    say(a, &format!("{i}_{d}"), tear, &one);
                }
            }
        },
        TextWaitRun::Menu(m) => match &m.targets {
            Some(t) => crate::targets::desc(a, i, tear, m, t),
            None => {
                a.label(format!("TwDesc{i}"));
                menu(a, &format!("TwMenu{i}"), tear, m, false);
            }
        },
        TextWaitRun::VarSay(s) => crate::var_waits::var_say(a, i, tear, s),
    }
}

/// The break classes of the game font's glyphs and the pair table the
/// line breaker reads (textwait.asm ▸ TwClass, TwNextLine): ldh-tables'
/// `break_class` and `PAIR_TABLE`, so the ROM breaks where the interpreter
/// does. A class is its index in `PAIR_CLASSES`, and 6 is a space; glyph 0
/// (the blank tile) is `other`.
fn classes(a: &mut Asm, p: &Program) {
    use ldh_tables::{BreakClass, PAIR_TABLE, break_class};
    let class = |c: char| match break_class(c) {
        BreakClass::Space => 6,
        other => other.pair_index().unwrap_or(5),
    };
    let row: Vec<String> = std::iter::once(5)
        .chain(p.font.iter().map(|&c| class(c)))
        .map(|c| c.to_string())
        .collect();
    // Each on a page of its own, so a lookup is a load of the low byte.
    a.section("text waits", 1, "glyph classes", "ROM0, ALIGN[8]");
    a.label("GlyphClass:");
    for chunk in row.chunks(16) {
        a.op(format!("db {}", chunk.join(", ")));
    }
    // A row of eight: the class before, then the class after.
    a.section("text waits", 1, "pair breaks", "ROM0, ALIGN[8]");
    a.label("PairBreak:");
    for r in PAIR_TABLE {
        let mut cells: Vec<String> = r.iter().map(|&b| u8::from(b).to_string()).collect();
        cells.extend(["0".to_owned(), "0".to_owned()]);
        a.op(format!("db {}", cells.join(", ")));
    }
}

fn word(cell: u16) -> String {
    hex(cell)
}

fn say(a: &mut Asm, i: &str, tear: u8, s: &SayWait) {
    // Flag bit 1: the pages are found at run time (textwait.asm ▸ SD_FLAGS).
    let tear = tear | u8::from(s.dynamic.is_some()) << 1;
    a.label(format!("TwDesc{i}"));
    a.op(format!("db 0, {tear}, {}, {}", s.every, s.rows.len()));
    a.op(format!("dw TwRows{i}, {}", lit_label(s.blank)));
    a.op(format!("dw {}, {}", word(s.more.0), lit_label(s.more.1)));
    a.op(format!("db {}", s.pages.len()));
    let choice = if s.choice.is_some() {
        format!("TwChoice{i}")
    } else {
        "0".into()
    };
    a.op(format!("dw TwPages{i}, {choice}"));
    if let Some(d) = &s.dynamic {
        a.op(format!("dw {}, {}, TwText{i}", word(d.block), word(d.buf)));
    }
    a.label(format!("TwRows{i}"));
    if !s.rows.is_empty() {
        let rows: Vec<String> = s.rows.iter().map(|&r| word(r)).collect();
        a.op(format!("dw {}", rows.join(", ")));
    }
    if let Some(d) = &s.dynamic {
        a.label(format!("TwText{i}"));
        let cells: Vec<String> = d.lines.iter().map(|&c| word(c)).collect();
        a.op(format!("dw {}", cells.join(", ")));
    }
    a.label(format!("TwPages{i}"));
    if !s.pages.is_empty() {
        let pages: Vec<String> = (0..s.pages.len())
            .map(|p| format!("TwPage{i}_{p}"))
            .collect();
        a.op(format!("dw {}", pages.join(", ")));
    }
    for (p, lines) in s.pages.iter().enumerate() {
        a.label(format!("TwPage{i}_{p}"));
        a.op(format!("db {}", lines.len()));
        for &(cell, lit) in lines {
            a.op(format!("dw {}, {}", word(cell), lit_label(lit)));
        }
    }
    if let Some((cell, lit, m)) = &s.choice {
        a.label(format!("TwChoice{i}"));
        a.op(format!("dw {}, {}", word(*cell), lit_label(*lit)));
        menu(a, &format!("TwMenu{i}"), tear, m, true);
    }
}

/// A menu's descriptor, here, its tables after it under `name`.
fn menu(a: &mut Asm, name: &str, tear: u8, m: &MenuWait, drawn: bool) {
    let flags = tear
        | u8::from(m.wrap) << 1
        | u8::from(m.across) << 2
        | u8::from(m.cursor.is_some()) << 3
        | u8::from(drawn) << 4;
    let start = m.start.unwrap_or(0xFF);
    a.op(format!("db 1, {flags}, {}, {start}", m.cells.len()));
    let (mark, space) = m
        .cursor
        .map_or(("0".to_owned(), "0".to_owned()), |(mk, sp)| {
            (lit_label(mk), lit_label(sp))
        });
    a.op(format!("dw {name}Cells, {name}Enabled, {mark}, {space}"));
    a.op(format!("db {}", m.writes.len()));
    a.op(format!("dw {name}Writes"));
    a.label(format!("{name}Cells"));
    if !m.cells.is_empty() {
        let cells: Vec<String> = m.cells.iter().map(|&c| word(c)).collect();
        a.op(format!("dw {}", cells.join(", ")));
    }
    a.label(format!("{name}Enabled"));
    if !m.enabled.is_empty() {
        let en: Vec<String> = m.enabled.iter().map(|&e| u8::from(e).to_string()).collect();
        a.op(format!("db {}", en.join(", ")));
    }
    a.label(format!("{name}Writes"));
    for &(cell, lit) in &m.writes {
        a.op(format!("dw {}, {}", word(cell), lit_label(lit)));
    }
}

/// `TextMarks`, as a tick publishes (queue.asm ▸ Publish) and as a full
/// queue lands a display-off tick's records (▸ FlushPending): the tick's
/// records added to `hPublished`, and each mark its writes left set to
/// it: one loop over the states, which lie [`TEXT_WAIT_STATE`] apart, so
/// its bytes do not grow with the sites (06 Revision 1235), run only when
/// `wTwMarked` says a state was left with a mark to set (textwait.asm ▸
/// TwLeave). The sites of one trail share a state (ldh-lower
/// wait_slots.rs), so the loop walks the states, not the sites, and stops
/// before the bytes placed after them. A, BC and HL die.
fn marks(a: &mut Asm, p: &Program) {
    let first = p.text_waits.iter().map(|w| w.state).min().unwrap_or(0);
    let last = p.text_waits.iter().map(|w| w.state).max().unwrap_or(0);
    debug_assert!(
        (p.text_waits.iter()).all(|w| (w.state - first) % TEXT_WAIT_STATE == 0),
        "the states lie TEXT_WAIT_STATE apart (ldh-lower wait_slots.rs ▸ place)"
    );
    // textwait.asm ▸ TW_MARKP, and TW_MARK the word before it.
    let markp = first + 11;
    let end = markp + (last - first) + TEXT_WAIT_STATE;
    a.label("TextMarks");
    a.op("ldh a, [hPendingCount]");
    a.op("ld c, a");
    a.op("ldh a, [hPublished]");
    a.op("add c");
    a.op("ldh [hPublished], a");
    a.op("ld c, a");
    a.op("ldh a, [hPublished + 1]");
    a.op("adc 0");
    a.op("ldh [hPublished + 1], a");
    a.op("ld b, a");
    a.op("ld a, [wTwMarked]");
    a.op("and a");
    a.op("ret z");
    a.op("xor a");
    a.op("ld [wTwMarked], a");
    a.op(format!("ld hl, {}", hex(markp)));
    a.label(".site");
    a.op("ld a, [hl]");
    a.op("and a");
    a.op("jr z, .kept");
    a.op("ld [hl], 0");
    a.op("dec hl");
    a.op("ld [hl], b");
    a.op("dec hl");
    a.op("ld [hl], c");
    a.op("inc hl");
    a.op("inc hl");
    a.label(".kept");
    a.op("ld a, l");
    a.op(format!("add {TEXT_WAIT_STATE}"));
    a.op("ld l, a");
    a.op("jr nc, .same");
    a.op("inc h");
    a.label(".same");
    a.op(format!("cp LOW({})", hex(end)));
    a.op("jr nz, .site");
    a.op("ld a, h");
    a.op(format!("cp HIGH({})", hex(end)));
    a.op("jr nz, .site");
    a.op("ret");
}
