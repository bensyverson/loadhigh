//! What a test's `played(s)` reads on the ROM (07 ▸ `ldh test`, Revision
//! 59: "a byte per effect the harness clears before each tick";
//! project/design/patterns.md Errata 97): a WRAM byte per sound effect, which
//! every `play` of it sets to 1, whether or not the ROM sounds it (an
//! inline tone through the effect player, a `.sfx` file's effect not
//! yet), as the interpreter records the request at the `play`. Nothing
//! on the ROM reads it; `ldh test --on rom` clears it before each tick and
//! reads it at the tick's stop, by its symbol `wPlayed_<sfx>`.

use ldh_ir::ast::{self, AssetId, Origin};
use ldh_ir::lir::{Op, Operand, Symbol};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;

/// The byte's symbol prefix; the effect's name follows.
pub(crate) const PLAYED: &str = "wPlayed_";

/// Each sound effect's byte, placed at `at` on.
pub(crate) fn place(
    m: &Model<'_>,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) {
    for d in m.p.assets.iter().filter(|a| a.kind == ast::AssetKind::Sfx) {
        let address = crate::statics::place(at, 1, page);
        words.push(Symbol {
            name: format!("{PLAYED}{}", d.name),
            address,
            bytes: 1,
        });
    }
}

/// `play id`'s mark: its effect's byte set to 1.
pub(crate) fn mark(l: &mut Lower<'_>, o: &Origin, id: AssetId) -> Result<(), LowerError> {
    let name = format!("{PLAYED}{}", l.m.p.assets[id.index()].name);
    let address = l
        .statics
        .words
        .iter()
        .find(|w| w.name == name)
        .map(|w| w.address)
        .ok_or_else(|| LowerError::Internal(format!("no word {name}")))?;
    l.op(
        o,
        Op::Copy {
            dst: Operand::Abs {
                address,
                ty: Scalar::U8,
            },
            src: Operand::Imm {
                value: 1,
                ty: Scalar::U8,
            },
        },
    );
    Ok(())
}
