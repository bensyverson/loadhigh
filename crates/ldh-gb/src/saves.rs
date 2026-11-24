//! `save`, `restore` and `has_save` (05 ▸ Save/SRAM, Revision 690;
//! patterns.md Errata 121): saves.asm's routines, embedded when code
//! calls one, their constants, and the save record's header and table in
//! ROM. The format is ldh-ir's (sav.rs), which the interpreter's save
//! memory holds too.

use ldh_ir::lir::{
    Operand, Program, SAV_TEXT_BYTES, SAVE_WORDS, SAVE_WORDS_BYTES, SavedVar, Saves, VarSeg,
};
use ldh_ir::sav;

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

/// The save routines' assembly.
pub(crate) const SAVES: &str = include_str!("saves.asm");

/// Whether the program's code saves, restores or asks for a save, the fact
/// its save record's constants and table are emitted for and the one
/// ldh-lower refuses colliding glyph codes under (`Program::saves_code`).
pub(crate) fn any(p: &Program) -> bool {
    p.saves_code()
}

fn saves(p: &Program) -> Result<&Saves, EmitError> {
    p.saves
        .as_ref()
        .ok_or_else(|| EmitError::Lir("a save built-in with no save record".into()))
}

/// The save record's constants, before the routines.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    let s = saves(p)?;
    let vars = u8::try_from(s.vars.len())
        .map_err(|_| EmitError::Lir(format!("{} `saved` vars", s.vars.len())))?;
    let base = 0xA000 + s.layout().header_len();
    // The bytes a save writes and its checksum covers: the records and the
    // end tag, at most the stride.
    let lens: Vec<u16> = s.vars.iter().map(|v| v.bytes).collect();
    let used = sav::Layout::used(&lens)
        .filter(|&n| n <= s.stride)
        .ok_or_else(|| EmitError::Lir("a save record past its slot's stride".into()))?;
    a.op(format!("DEF SAV_SLOTS EQU {}", s.slots));
    a.op(format!("DEF SAV_STRIDE EQU {}", s.stride));
    a.op(format!("DEF SAV_USED EQU {used}"));
    a.op(format!("DEF SAV_BASE EQU {}", hex(base)));
    a.op(format!("DEF SAV_VARS EQU {vars}"));
    a.op(format!("DEF SAV_FIXED EQU {}", sav::HEADER_FIXED));
    a.op(format!("DEF SAV_ID EQU {}", sav::MAGIC.len() + 1));
    a.op(format!("DEF SAV_BANK EQU {}", hex(sav::BANK as u16)));
    a.op(format!("DEF SAV_SEED EQU {}", hex(sav::CHECKSUM_SEED)));
    // A `saved` canvas's record: its restore marks its tiles (Revision
    // 1626; saves.asm ▸ SavSegOut).
    let canvas = |v: &SavedVar| (v.segs.iter()).any(|g| matches!(g, VarSeg::Canvas { .. }));
    if s.vars.iter().any(canvas) {
        a.op("DEF SAV_CANVASES EQU 1");
    }
    // A text leaf's record and glyph table (question 996 (a)): the glyphs
    // descriptor, whose copies a wide text place's run is, is the first
    // descriptor when the program's saved set holds text; the table holds
    // the game font's glyphs, entry 0 the blank.
    if s.holds_text() {
        a.op(format!("DEF SAV_TEXT_RECORD EQU {}", sav::TEXT_RECORD));
        a.op("DEF SAV_TEXT_DESC EQU 1");
        a.op(format!("DEF SAV_TEXT_CAP EQU {}", sav::TEXT_CAP));
        a.op(format!("DEF SAV_TEXT_BYTES EQU {}", SAV_TEXT_BYTES));
        a.op(format!(
            "DEF SAV_GLYPHS_N EQU {}",
            sav::game_glyphs(&p.font, &p.fonts).len() + 1
        ));
    }
    let words = p
        .memory
        .symbol(SAVE_WORDS)
        .filter(|s| s.bytes == SAVE_WORDS_BYTES)
        .ok_or_else(|| EmitError::Lir(format!("no {SAVE_WORDS} of {SAVE_WORDS_BYTES} bytes")))?;
    let mut at = words.address;
    for (name, bytes) in WORDS {
        a.op(format!("DEF {name} EQU {}", hex(at)));
        at += bytes;
    }
    debug_assert_eq!(at - words.address, SAVE_WORDS_BYTES);
    Ok(())
}

/// saves.asm's words in [`SAVE_WORDS`], in order, and their bytes.
const WORDS: [(&str, u16); 8] = [
    ("wSavSlot", 1),
    ("wSavTab", 2),
    ("wSavLeft", 1),
    ("wSavStride", 2),
    ("wSavEnd", 2),
    ("wSavLen", 2),
    ("wSavSeg", 2),
    ("wSavWr", 2),
];

/// This build's header bytes (`SaveHeader`), each var's entry
/// (`SaveTable`: dw tag, dw record bytes, dw WRAM address, dw segments)
/// and each var's segments (`SaveSegs`: db kind, dw len — 0 a raw run of
/// len bytes, 1 a text leaf, 2 a `saved` canvas's buffer, whose row is
/// followed by db its handle — ended with $FF; 0 in the entry's last word
/// when the record's value is the WRAM image whole).
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    let s = saves(p)?;
    a.section(file, 1, "save record", "ROM0");
    a.label("SaveHeader:");
    let header: Vec<String> = s
        .layout()
        .header()
        .iter()
        .map(|b| format!("${b:02X}"))
        .collect();
    a.op(format!("db {}", header.join(", ")));
    a.label("SaveTable:");
    // The seg lists come after the table's rows, which the restore walks
    // contiguously (saves.asm ▸ .find).
    let mut lists: Vec<(usize, &SavedVar)> = Vec::new();
    for (i, v) in s.vars.iter().enumerate() {
        let segs = if v.segs.is_empty() {
            "0".to_owned()
        } else {
            lists.push((i, v));
            format!("SaveSegs_{i}")
        };
        a.op(format!(
            "dw {}, {}, {}, {}",
            hex(v.bytes),
            hex(v.tag),
            hex(v.address),
            segs
        ));
    }
    for (i, v) in lists {
        a.label(format!("SaveSegs_{i}:"));
        for seg in &v.segs {
            let (kind, len) = match seg {
                VarSeg::Raw { len, .. } => (0, *len),
                VarSeg::Canvas { handle, len } => {
                    // Its row, then the handle a restore marks.
                    a.op(format!(
                        "db 2, LOW({}), HIGH({}), {handle}",
                        hex(*len),
                        hex(*len)
                    ));
                    continue;
                }
                // A descriptor, a count and 128 glyph numbers.
                VarSeg::Text { .. } => (1, 131),
            };
            a.op(format!("db {kind}, LOW({}), HIGH({})", hex(len), hex(len)));
        }
        a.op("db $FF");
    }
    // The glyph table (question 996 (a)): the game font's glyphs, two
    // bytes each, entry n the code of glyph number n — entry 0 the blank,
    // which a scalar the build's glyphs lack restores as, its code its own
    // ([`sav::BLANK_CODE`]; review rv226 F7). ROM0 when the program is
    // banked and bank 1 when not, as `var_fonts` (06 ▸ Banking): a banked
    // scene keeps its own bank mapped, so only ROM0 is seen from every
    // scene's bank (review rv226 F3).
    if s.holds_text() {
        let kind = if a.bank.banked() {
            "ROM0"
        } else {
            crate::rom0::BANK1
        };
        a.section(file, 1, "save glyph table", kind);
        a.label("SavGlyphs:");
        a.op(format!("dw {}", hex(sav::BLANK_CODE)));
        for &c in sav::game_glyphs(&p.font, &p.fonts) {
            let code = sav::glyph_code(&ldh_ir::ast::Glyph::Char(c));
            a.op(format!("dw {}", hex(code)));
        }
    }
    Ok(())
}

/// `save(slot)`.
pub(crate) fn save(a: &mut Asm, slot: &Operand) {
    load_byte(a, slot, 0);
    a.op("call SaveSlot");
}

/// `restore(slot)`, its answer into `ok` where it is kept.
pub(crate) fn restore(a: &mut Asm, slot: &Operand, ok: Option<&Operand>) -> Result<(), EmitError> {
    load_byte(a, slot, 0);
    a.op("call RestoreSlot");
    ok.map_or(Ok(()), |ok| store_byte(a, ok, 0))
}

/// `dst = has_save(slot)`.
pub(crate) fn has_save(a: &mut Asm, slot: &Operand, dst: &Operand) -> Result<(), EmitError> {
    load_byte(a, slot, 0);
    a.op("call HasSaveSlot");
    store_byte(a, dst, 0)
}
