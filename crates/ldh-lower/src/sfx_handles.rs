//! Sound effects through a handle (leaf 8jXhZR; patterns.md Errata 224):
//! a `sfx` as a value is its sound's number, K11's operand (1 for the
//! program's first `sfx`), one byte in a frame or a temporary, so a `sfx`
//! parameter is copied into its callee's frame as a scalar is. `play s` of
//! a handle tests the byte against each of the program's sounds and plays
//! the one it names as `play` of that sound's name does (stmts.rs ▸ play),
//! the `played` observer's mark included.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Compare, Cond, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// Whether `t` is a `sfx` handle's type.
pub(crate) fn is_sfx(t: &ast::Type) -> bool {
    matches!(t, ast::Type::Asset(ast::AssetKind::Sfx))
}

/// Sound `id`'s number, K11's operand: its place among the program's
/// `sfx` declarations, from 1.
pub(crate) fn number(p: &ast::Program, id: ast::AssetId) -> usize {
    p.assets[..id.index()]
        .iter()
        .filter(|a| a.kind == ast::AssetKind::Sfx)
        .count()
        + 1
}

impl Lower<'_> {
    /// Sound `id` as a value: its number.
    pub(crate) fn sfx_value(&self, id: ast::AssetId, o: &Origin) -> Result<Operand, LowerError> {
        let n = u8::try_from(number(self.m.p, id))
            .map_err(|_| self.unsupported("a 256th sound effect", o))?;
        Ok(Operand::Imm {
            value: i64::from(n),
            ty: Scalar::U8,
        })
    }

    /// `play e`, `e` a handle: the sound whose number it holds.
    pub(crate) fn play_handle(&mut self, o: &Origin, e: &ast::Expr) -> Result<(), LowerError> {
        if !is_sfx(&e.ty) {
            return Err(self.unsupported("a `play` of a computed song", o));
        }
        let byte = self.expr(e)?;
        let sounds: Vec<ast::AssetId> = self
            .m
            .p
            .assets
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == ast::AssetKind::Sfx)
            .map(|(i, _)| ast::AssetId(i as u32))
            .collect();
        let join = self.new_block(o);
        for id in sounds {
            let (hit, next) = (self.new_block(o), self.new_block(o));
            let n = self.sfx_value(id, o)?;
            self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Eq,
                        a: byte.clone(),
                        b: n,
                    },
                    then: hit,
                    otherwise: next,
                },
            );
            self.enter(hit);
            self.play_sound(o, id)?;
            self.finish(o, Term::Goto(join));
            self.enter(next);
        }
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(())
    }
}
