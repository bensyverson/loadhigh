//! `none` outside a binary operator where no optional meets it (review
//! rv64b F5 and F6), worded as today's checker words each
//! (none_places.rs): a unary operand, a numeric built-in's argument, a
//! shift's count that is an `if` of literals, and an `if` of literals with
//! no context. Each `none`, plain or among an `if`'s literal values, is one
//! D-TYPE-MISMATCH with a remedy that can be followed; several took
//! D-ANNOTATION-NEEDED's example `let w: Walker? = none`, which named a
//! kind the program never declared.

use ldh_ir::ast::Origin;

use super::work::PendingIf;
use super::{Elab, Lit, Reported, Val};
use crate::none_operand::NONE_AS_NUMBER;

/// The origins of the `none`s `v` is or holds: itself, or each `none`
/// among the values of a waiting `if` of literals, nested ones included.
pub(super) fn nones(v: &Val) -> Vec<Origin> {
    let mut out = Vec::new();
    let mut todo = vec![v];
    while let Some(v) = todo.pop() {
        match v {
            Val::Lit {
                lit: Lit::None,
                origin,
            } => out.push(*origin),
            Val::Pending(p) => {
                todo.push(&p.otherwise);
                todo.push(&p.then);
            }
            _ => {}
        }
    }
    out
}

impl<'a> Elab<'a, '_> {
    /// Each `none` of `v` ([`nones`]) refused as `want` in `place`, with
    /// `remedy`; the first report, or None where `v` holds no `none`.
    #[inline(never)]
    pub(super) fn refuse_nones(
        &mut self,
        v: &Val,
        (want, place): (&str, &str),
        remedy: &str,
    ) -> Option<Reported> {
        let mut first = None;
        for o in nones(v) {
            let why = self.none_mismatch(o, (want, place.to_owned()), remedy);
            first.get_or_insert(why);
        }
        first
    }

    /// A waiting `if` of literals with no context that holds `none` beside
    /// a number: each `none` refused as a number in the value of the `if`
    /// it stands in (`then value of if`), as a plain `none` beside a
    /// literal is (08 Revision 124). None where `p` holds no `none`, or
    /// nothing but `none`s, which is D-ANNOTATION-NEEDED's.
    #[inline(never)]
    pub(super) fn unsettled_nones(&mut self, p: &PendingIf) -> Option<Reported> {
        let lits = PendingIf::literals_of(&p.then, &p.otherwise);
        if !lits.contains(&Lit::None) || lits.iter().all(|l| *l == Lit::None) {
            return None;
        }
        let mut first = None;
        let mut todo = vec![p];
        while let Some(p) = todo.pop() {
            for (v, which) in [(&p.then, "then"), (&p.otherwise, "else")] {
                match v {
                    Val::Lit {
                        lit: Lit::None,
                        origin,
                    } => {
                        let place = format!("{which} value of if");
                        let why = self.none_mismatch(*origin, ("a number", place), NONE_AS_NUMBER);
                        first.get_or_insert(why);
                    }
                    Val::Pending(q) => todo.push(q),
                    _ => {}
                }
            }
        }
        first
    }

    /// The example D-ANNOTATION-NEEDED gives for `none` with no context: a
    /// kind the program declares (the first by name), else `Dir`, which
    /// every program has, so the remedy can be followed (08 Revision 124).
    pub(super) fn none_example(&self) -> String {
        let kind = self
            .decls
            .kinds
            .names()
            .iter()
            .find(|k| !k.contains('.'))
            .copied()
            .unwrap_or("Dir");
        format!("let w: {kind}? = none")
    }
}
