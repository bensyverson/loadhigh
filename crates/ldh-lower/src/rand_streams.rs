//! `rand` of a named stream (leaf 2pEmZm; patterns.md Errata 236): each
//! `rng NAME seeded N` is a WRAM word, `wRng_<NAME>`, that power-on sets
//! to its seed as it sets a `var`'s start (an untraced `var` field), and
//! `Op::Rand` names the word; the trace shows it as `rng.<NAME>`, as the
//! interpreter's snapshot does (ldh-interp snapshot.rs). `bag.reseed(n)`
//! copies `n` into the word (04 ▸ 6, Revision 1554), 0 included: the ROM
//! has no debug check, so a stream reseeded 0 stays at 0.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Field, Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The word's name of stream `name`.
pub(crate) fn word_name(name: &str) -> String {
    format!("wRng_{name}")
}

/// Places each stream's word through `word` (name, bytes → address), and
/// gives its power-on start as an untraced field.
pub(crate) fn words(p: &ast::Program, word: &mut dyn FnMut(String, u16) -> u16) -> Vec<Field> {
    p.rngs
        .iter()
        .map(|r| Field {
            name: format!("rng.{}", r.name),
            offset: word(word_name(&r.name), 2),
            ty: Scalar::U16,
            start: i64::from(r.seed.unwrap_or(1)),
            traced: false,
            when: None,
        })
        .collect()
}

impl Lower<'_> {
    /// `s.reseed(n)`, call `c`: the seed copied into the stream's word.
    pub(crate) fn reseed(
        &mut self,
        o: &Origin,
        s: ast::RngId,
        c: &ast::Call,
    ) -> Result<(), LowerError> {
        let [ast::Arg::Value(n)] = c.args.as_slice() else {
            return Err(LowerError::Internal("a `reseed` of other arguments".into()));
        };
        let src = self.expr(n)?;
        let dst = Operand::Abs {
            address: self.rng_word(s, o)?,
            ty: Scalar::U16,
        };
        self.op(o, Op::Copy { dst, src });
        Ok(())
    }

    /// Stream `s`'s word.
    pub(crate) fn rng_word(&self, s: ast::RngId, o: &Origin) -> Result<u16, LowerError> {
        let name = word_name(&self.m.p.rngs[s.index()].name);
        self.statics
            .words
            .iter()
            .find(|w| w.name == name)
            .map(|w| w.address)
            .ok_or_else(|| LowerError::Internal(format!("{}: no {name}", self.m.at(o))))
    }
}
