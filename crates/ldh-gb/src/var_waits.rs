//! A say in a variable font's data on the ROM (textvar.asm; 05 ▸
//! Variable fonts): its descriptor, which goes with the code that steps
//! it (text_waits.rs ▸ body_data), and the fonts' glyph tables, which the
//! steps alone read.

use ldh_ir::lir::{Program, VarSayWait};

use crate::asm::{Asm, hex};

/// The owner of the glyph tables' section (cartridge.rs ▸ rom_class).
pub(crate) const VAR_FONTS: &str = "variable fonts";

/// A say in a variable font's descriptor: a say's (textwait.asm ▸ SD_*),
/// flag bit 2 set, its rows blanked from `TwZeros`, each page line's cell
/// and letters, then the font's glyph table and ▼'s glyph (textvar.asm ▸
/// VD_*). A line's letters are a count, then each one's glyph index.
pub(crate) fn var_say(a: &mut Asm, i: usize, tear: u8, s: &VarSayWait) {
    let flags = tear | 1 << 2;
    a.label(format!("TwDesc{i}"));
    a.op(format!("db 0, {flags}, {}, {}", s.every, s.rows.len()));
    a.op(format!("dw TwRows{i}, TwZeros"));
    a.op("dw 0, 0");
    a.op(format!("db {}", s.pages.len()));
    a.op(format!("dw TwPages{i}, 0"));
    a.op(format!("dw VarFont{}", s.font));
    a.op(format!("db {}", s.more));
    a.label(format!("TwRows{i}"));
    if !s.rows.is_empty() {
        let rows: Vec<String> = s.rows.iter().map(|&r| hex(r)).collect();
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
        for (l, (_, cell)) in lines.iter().zip(&s.rows).enumerate() {
            a.op(format!("dw {}, TwLine{i}_{p}_{l}", hex(*cell)));
        }
        for (l, letters) in lines.iter().enumerate() {
            a.label(format!("TwLine{i}_{p}_{l}"));
            let mut bytes = vec![letters.len().to_string()];
            bytes.extend(letters.iter().map(|g| g.to_string()));
            a.op(format!("db {}", bytes.join(", ")));
        }
    }
}

/// `TwZeros`, a box row of the blank tile as a literal (its length first),
/// and each variable font's glyph table: index 0 draws nothing, and each
/// glyph is its width, then its 8 rows masked to it. Only the steps read
/// them, so a program that switches no bank keeps them in bank 1, which
/// is always mapped there (06 Revision 1235), and a banked one in ROM0,
/// which every scene's bank sees.
pub(crate) fn var_fonts(a: &mut Asm, p: &Program, file: &str) {
    let kind = if a.bank.banked() {
        "ROM0"
    } else {
        crate::rom0::BANK1
    };
    a.section(file, 1, VAR_FONTS, kind);
    a.label("TwZeros:");
    a.op("db 20");
    a.op("ds 20, 0");
    for (f, font) in p.var_fonts.iter().enumerate() {
        a.label(format!("VarFont{f}:"));
        a.op("db 0, 0, 0, 0, 0, 0, 0, 0, 0");
        for (_, w, rows) in &font.glyphs {
            let rows: Vec<String> = rows.iter().map(|r| format!("${r:02X}")).collect();
            a.op(format!("db {w}, {}", rows.join(", ")));
        }
    }
}
