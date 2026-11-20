//! `rand` of a named stream (leaf 2pEmZm; patterns.md Errata 236): each
//! `rng NAME seeded N` is a WRAM word, `wRng_<NAME>`, that power-on sets
//! to its seed as it sets a `var`'s start (an untraced `var` field), and
//! `Op::Rand` names the word; the trace shows it as `rng.<NAME>`, as the
//! interpreter's snapshot does (ldh-interp snapshot.rs).

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::Field;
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
