//! The built-in text waits on the ROM (textwait.asm; patterns.md Errata
//! 111): `TEXT_WAITS` and the scratch block's addresses, each site's
//! descriptor in ROM, `TextMarks` (which sets the marks of a tick's
//! writes as it publishes), and the start and step ops. A program with no
//! text wait emits none of it.

use ldh_ir::lir::{MenuWait, Operand, Program, SayWait, StoredSay, TextWait, TextWaitRun};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::store_byte;
use crate::text::lit_label;

/// The engine's assembly.
pub(crate) const TEXTWAIT: &str = include_str!("textwait.asm");

/// textwait.asm's scratch block, before the sites' states: its copy of the
/// state it steps (20 bytes), then the descriptor's, the menu's and the
/// state's pointers and the next letter's source.
const CUR: u16 = 0;
const DESC: u16 = 20;
const MENU: u16 = 22;
const STATE: u16 = 24;
const SRC: u16 = 26;

/// The palettes' shadow for an `await fade`'s shift (fade.asm ▸
/// FadePalettes).
const SHADES: [u8; 4] = [0xE4, 0x90, 0x40, 0x00];

pub(crate) fn any(p: &Program) -> bool {
    !p.text_waits.is_empty()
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
    ] {
        a.op(format!("DEF {name} EQU {}", hex(base + off)));
    }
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
        None => a.op(format!("ld hl, TwDesc{site}")),
    }
    a.op(format!("ld bc, {}", hex(w.state)));
    a.op("call TwStart");
    Ok(())
}

fn stored(w: &TextWait) -> Option<&StoredSay> {
    match &w.run {
        TextWaitRun::Say(s) => s.stored.as_ref(),
        TextWaitRun::Menu(_) => None,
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
        None => a.op(format!("ld hl, TwDesc{site}")),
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
const TW_TAG: u16 = 18;
const TW_INDEX: u16 = 19;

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
    a.op(format!("ld a, [{}]", hex(w.state + TW_INDEX)));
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

/// Each site's descriptor, and `TextMarks`.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "text waits", "ROM0");
    for (i, w) in p.text_waits.iter().enumerate() {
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
            TextWaitRun::Menu(m) => {
                a.label(format!("TwDesc{i}"));
                menu(a, &format!("TwMenu{i}"), tear, m, false);
            }
        }
    }
    marks(a, p);
}

fn word(cell: u16) -> String {
    hex(cell)
}

fn say(a: &mut Asm, i: &str, tear: u8, s: &SayWait) {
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
    a.label(format!("TwRows{i}"));
    if !s.rows.is_empty() {
        let rows: Vec<String> = s.rows.iter().map(|&r| word(r)).collect();
        a.op(format!("dw {}", rows.join(", ")));
    }
    a.label(format!("TwPages{i}"));
    let pages: Vec<String> = (0..s.pages.len())
        .map(|p| format!("TwPage{i}_{p}"))
        .collect();
    a.op(format!("dw {}", pages.join(", ")));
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
/// it. A, BC and HL die.
fn marks(a: &mut Asm, p: &Program) {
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
    for (i, w) in p.text_waits.iter().enumerate() {
        // textwait.asm ▸ TW_MARKP and TW_MARK.
        a.op(format!("ld hl, {}", hex(w.state + 11)));
        a.op("ld a, [hl]");
        a.op("and a");
        a.op(format!("jr z, .kept{i}"));
        a.op("ld [hl], 0");
        a.op(format!("ld hl, {}", hex(w.state + 9)));
        a.op("ld [hl], c");
        a.op("inc hl");
        a.op("ld [hl], b");
        a.label(format!(".kept{i}"));
    }
    a.op("ret");
}
