//! `saved` vars and `save`, `restore` and `has_save` (05 ▸ Save/SRAM,
//! Revision 690; patterns.md Errata 121): each `saved` var stays in WRAM
//! as any `var`, and the save record is a table of its tag, address and
//! bytes, which ldh-gb's save code walks into and out of a slot of SRAM in
//! ldh-ir's `.sav` format, the one the interpreter's save memory holds.
//! The records follow the typed AST's order of globals, which is by name,
//! the order the interpreter writes them in (ldh-interp save.rs), then each `saved`
//! canvas's buffer in the canvases' declaration order (05 ▸ Save/SRAM,
//! Revision 1626), and the slots the layout ldh-ir's `sav::Layout::of`
//! gives, under `game { save_slots: N }` or derived from the saved set.

use ldh_ir::ast::{self, Builtin, Origin};
use ldh_ir::lir::{self, Op, Operand};
use ldh_ir::sav::{self, Layout};

use crate::LowerError;
use crate::code::{Lower, ScriptCode};
use crate::model::Model;
use crate::statics::Statics;

/// The `saved` vars, in the typed AST's order, by name.
fn saved(p: &ast::Program) -> impl Iterator<Item = (usize, &ast::GlobalDecl)> {
    (p.globals.iter().enumerate()).filter(|(_, g)| g.saved && g.mutability == ast::Mutability::Var)
}

/// Refuses, by name, the first `saved` var in name order whose type
/// the save record cannot hold, by ldh-ir's one rule (`sav::image_len`,
/// which the interpreter reads too; review rv165 F2): a union whose
/// variant holds text, an array of text, an actor reference, a ring, a
/// handle other than a map's; before the statics, which refuse a type
/// they keep in no slot without saying why.
pub(crate) fn refuse_unsaveable(m: &Model<'_>) -> Result<(), LowerError> {
    for (_, g) in saved(m.p) {
        if let Err(why) = sav::image_len(m.p, &g.ty) {
            return Err(LowerError::Unsupported {
                what: why.what().into(),
                at: m.at(&g.origin),
            });
        }
    }
    Ok(())
}

/// Refuses two glyphs whose save codes collide (ldh-ir `sav::glyph_code`,
/// question 996 (a)): the game font's glyphs are the table the ROM's
/// save code maps its numbers through, and one code for two of them
/// would restore one as the other. The blank is entry 0, so a glyph whose
/// code is [`sav::BLANK_CODE`] collides with it (review rv226 F7). The
/// collision is a property of the source — a scalar past the BMP and
/// another 6400 scalars from it, or a Private Use char such a scalar's
/// code lands on — so no one literal is at fault; `at` names the first
/// `saved` var whose record reads the table (review rv226 F4).
pub(crate) fn check_codes(font: &[char], at: Option<String>) -> Result<(), LowerError> {
    let mut seen: std::collections::HashMap<u16, char> =
        std::collections::HashMap::from([(sav::BLANK_CODE, sav::BLANK_GLYPH)]);
    for &c in font {
        let code = sav::glyph_code(&ldh_ir::ast::Glyph::Char(c));
        if let Some(&other) = seen.get(&code) {
            return Err(LowerError::Unsupported {
                what: format!(
                    "two glyphs the save record spells alike (05 ▸ Save/SRAM): \
                     {other:?} and {c:?} share code {code:#06x}"
                ),
                at: at.unwrap_or_default(),
            });
        }
        seen.insert(code, c);
    }
    Ok(())
}

/// The place a save-format refusal names: the first `saved` var whose type
/// holds text, the record that reads the build's glyph table.
pub(crate) fn saved_text_at(m: &Model<'_>) -> Option<String> {
    saved(m.p)
        .find(|(_, g)| crate::composite::holds_text(m.p, &g.ty))
        .map(|(_, g)| m.at(&g.origin))
}

/// Places the save routines' working words ([`lir::SAVE_WORDS`]) at
/// `end`, where some code saves, restores or asks `has_save`, past the
/// state, the write queue and the text waits, as they keep WRAM (Errata
/// 298: in HRAM they passed its 127 bytes beside the other kernels'); and
/// the glyph scratch a saved text's showing reads through its descriptor
/// (question 996 (a)), when the saved set holds text. The end of what it
/// placed.
pub(crate) fn place_words(
    code: &[ScriptCode],
    profile: &ldh_target::Profile,
    symbols: &mut Vec<lir::Symbol>,
    end: u16,
    text: bool,
) -> Result<u16, LowerError> {
    let saves = code
        .iter()
        .flat_map(|c| &c.blocks)
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                Op::Save { .. } | Op::Restore { .. } | Op::HasSave { .. }
            )
        });
    if !saves {
        return Ok(end);
    }
    let bytes = lir::SAVE_WORDS_BYTES + u16::from(text) * lir::SAV_TEXT_BYTES;
    let new_end = u32::from(end) + u32::from(bytes);
    // One side of WRAM's second 4 KB, as the queue keeps (glyphs.rs).
    let half = u32::from(profile.wram.start() + profile.wram.len() / 2);
    let at = if u32::from(end) < half && new_end > half {
        half
    } else {
        u32::from(end)
    };
    let new_end = at + u32::from(bytes);
    if new_end + u32::from(profile.stack_bytes) > u32::from(profile.wram.end()) + 1 {
        return Err(crate::overrun::error(
            crate::overrun::Failed {
                what: "a program whose state, write queue and save words overrun WRAM",
                region: "save words",
                need: u32::from(bytes),
                start: at,
                end: u32::from(end),
                symbols,
                at: String::new(),
            },
            profile,
        ));
    }
    symbols.push(lir::Symbol {
        name: lir::SAVE_WORDS.into(),
        address: at as u16,
        bytes: lir::SAVE_WORDS_BYTES,
    });
    if text {
        symbols.push(lir::Symbol {
            name: lir::SAV_TEXT.into(),
            address: u16::try_from(at + u32::from(lir::SAVE_WORDS_BYTES))
                .expect("the placement checked it fits"),
            bytes: lir::SAV_TEXT_BYTES,
        });
    }
    Ok(new_end as u16)
}

/// The save record of a program that declares save RAM: each `saved`
/// var's tag, its WRAM image's segments and its record's bytes, then each
/// `saved` canvas's of `canvases` (the program's, in declaration order),
/// and the slots their records make.
pub(crate) fn saves(
    m: &Model<'_>,
    statics: &Statics,
    canvases: &[lir::Canvas],
) -> Result<Option<lir::Saves>, LowerError> {
    let Some(sram) = m.p.game.as_ref().and_then(|g| g.sram) else {
        return Ok(None);
    };
    let mut vars = Vec::new();
    for (i, g) in saved(m.p) {
        let slot = statics.vars.get(&(i as u32)).ok_or_else(|| {
            LowerError::Internal(format!("no WRAM place for `saved` var {}", g.name))
        })?;
        let tag = sav::tag(&g.name, &sav::type_form(m.p, &g.ty));
        // A reader finds a tag's first var alone (ldh-gb saves.asm).
        if vars.iter().any(|v: &lir::SavedVar| v.tag == tag) {
            return Err(LowerError::Unsupported {
                what: "two `saved` vars whose tags collide (05 ▸ Save/SRAM); rename one".into(),
                at: m.at(&g.origin),
            });
        }
        // The var's WRAM image in segments: raw byte runs copied as they
        // are, and text leaves, whose record is their glyphs' codes
        // (question 996 (a)). No text leaf, and the record's value is
        // the WRAM bytes whole.
        let segs = crate::composite::save_segs(&slot.leaves);
        let record = sav::image_len(m.p, &g.ty)
            .map_err(|_| LowerError::Internal("an unsaved var in the record".into()))?;
        let var = lir::SavedVar {
            tag,
            address: slot.offset,
            bytes: record,
            segs,
        };
        if var.segs.is_empty() {
            // The WRAM copy is the record's value: its bytes are the
            // format's.
            let bytes = crate::composite::size(&slot.leaves);
            if var.bytes != bytes {
                return Err(LowerError::Internal(format!(
                    "`saved` var {} takes {bytes} bytes in WRAM, not its record's {}",
                    g.name, var.bytes
                )));
            }
        } else if lir::Saves::wram_bytes(&var) != crate::composite::size(&slot.leaves) {
            return Err(LowerError::Internal(format!(
                "`saved` var {}'s segments do not cover its WRAM image",
                g.name
            )));
        }
        vars.push(var);
    }
    // A `saved` canvas's record is its buffer, tagged by its name and size
    // (ldh-ir canvas.rs ▸ `save_tag`), whose restore marks every tile.
    let set = ldh_ir::canvas::canvases(m.p);
    for (handle, (c, shared)) in canvases.iter().zip(&set.list).enumerate() {
        if !c.saved {
            continue;
        }
        let tag = ldh_ir::canvas::save_tag(&c.name, shared);
        if vars.iter().any(|v: &lir::SavedVar| v.tag == tag) {
            return Err(LowerError::Unsupported {
                what: format!(
                    "the `saved` canvas `{}`, whose save tag another record has (05 ▸ Save/SRAM)",
                    c.name
                ),
                at: String::new(),
            });
        }
        let handle = u8::try_from(handle)
            .map_err(|_| LowerError::Internal(format!("canvas {} past handle 255", c.name)))?;
        vars.push(lir::SavedVar {
            tag,
            address: c.buffer,
            bytes: c.bytes(),
            segs: vec![lir::VarSeg::Canvas {
                handle,
                len: c.bytes(),
            }],
        });
    }
    let lens: Vec<u16> = vars.iter().map(|v| v.bytes).collect();
    // `game { save_slots: N }` fixes the count (rulings ▸ Hundred-ninth
    // round 1), a set past its stride D-SAVE-SLOTS.
    let count = m.p.game.as_ref().and_then(|g| g.save_slots);
    let Some(Layout { slots, stride }) = Layout::of(sram, count, &lens) else {
        let at = saved(m.p).next().map(|(_, g)| m.at(&g.origin));
        return Err(LowerError::Unsupported {
            what: "a save record bigger than a slot of the save RAM (05 ▸ Save/SRAM)".into(),
            at: at.unwrap_or_default(),
        });
    };
    Ok(Some(lir::Saves {
        slots,
        stride,
        vars,
    }))
}

impl Lower<'_> {
    /// `save(slot)`, or `restore(slot)` as a statement, its answer dropped.
    pub(crate) fn save_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        let slot = self.slot_arg(c, o)?;
        let op = match c.callee {
            ast::Callee::Builtin(Builtin::Save) => Op::Save { slot },
            _ => Op::Restore { slot, ok: None },
        };
        self.op(o, op);
        Ok(())
    }

    /// `dst = restore(slot)` or `dst = has_save(slot)`.
    pub(crate) fn save_read(
        &mut self,
        c: &ast::Call,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let slot = self.slot_arg(c, o)?;
        let op = match c.callee {
            ast::Callee::Builtin(Builtin::HasSave) => Op::HasSave { slot, dst },
            _ => Op::Restore {
                slot,
                ok: Some(dst),
            },
        };
        self.op(o, op);
        Ok(())
    }

    /// The slot, a `u8` (05 ▸ Save/SRAM).
    fn slot_arg(&mut self, c: &ast::Call, o: &Origin) -> Result<Operand, LowerError> {
        match c.args.as_slice() {
            [ast::Arg::Value(v)] => self.expr(v),
            _ => Err(self.unsupported("a save built-in of other arguments", o)),
        }
    }
}
