//! `save`, `restore` and `has_save` (05 ▸ Save/SRAM, Revision 690;
//! patterns.md Errata 121): saves.asm's routines, embedded when code
//! calls one, their constants, and the save record's header and table in
//! ROM. The format is ldh-ir's (sav.rs), which the interpreter's save
//! memory holds too.

use ldh_ir::lir::{Op, Operand, Program, SAVE_WORDS, SAVE_WORDS_BYTES, Saves};
use ldh_ir::sav;

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

/// The save routines' assembly.
pub(crate) const SAVES: &str = include_str!("saves.asm");

/// Whether the program's code saves, restores or asks for a save.
pub(crate) fn any(p: &Program) -> bool {
    let blocks = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks));
    blocks.flat_map(|b| &b.ops).any(|op| {
        matches!(
            op,
            Op::Save { .. } | Op::Restore { .. } | Op::HasSave { .. }
        )
    })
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
const WORDS: [(&str, u16); 6] = [
    ("wSavSlot", 1),
    ("wSavTab", 2),
    ("wSavLeft", 1),
    ("wSavStride", 2),
    ("wSavEnd", 2),
    ("wSavLen", 2),
];

/// This build's header bytes (`SaveHeader`) and each var's entry
/// (`SaveTable`: dw tag, dw bytes, dw WRAM address).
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
    for v in &s.vars {
        a.op(format!(
            "dw {}, {}, {}",
            hex(v.tag),
            hex(v.bytes),
            hex(v.address)
        ));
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
