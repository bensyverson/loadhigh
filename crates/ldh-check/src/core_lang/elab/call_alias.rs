//! Whether D-INOUT-UNMARKED's fix would make a call D-EXCLUSIVITY (08;
//! review rv56 F1): `&` before an argument lends it to its `inout`
//! parameter, and a place lent beside another argument it overlaps is
//! refused, so the fix is withheld there. The overlap is today's checker's
//! rule (exclusivity.rs ▸ clashes), fed the Core's arguments. So is a
//! place the callee writes otherwise, its callees' writes included (review
//! rv59 F1): that half of D-EXCLUSIVITY is judged by the effect pass
//! (effects/by_value.rs ▸ lent_overlaps), whose verdict this reads.

use ldh_syntax::ast::LitKind;

use super::super::resolve::Res;
use super::super::tree::{Arg, Expr, ExprKind, Place, PlaceBase, Seg};
use super::Elab;
use super::call_args::ArgAt;
use crate::exclusivity::{ArgUse, clashes, index_text};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// Whether the argument at `at`, once marked `&`, overlaps another
    /// argument of its call as D-EXCLUSIVITY judges it.
    pub(super) fn lent_beside(&self, at: &ArgAt<'_, 'a>) -> bool {
        let (args, params, i, callee) = (at.args, at.params, at.i, at.callee);
        let sig = self.decls.syms.callable(callee);
        let writes = self.param_writes.get(callee);
        let uses: Vec<ArgUse<'_>> = args
            .iter()
            .zip(params)
            .enumerate()
            .map(|(k, (a, p))| {
                let path = self.arg_path(a);
                match sig.and_then(|s| s.params.get(k)) {
                    Some(sp) => ArgUse::new(
                        path,
                        &sp.ty,
                        p.inout,
                        writes.is_some_and(|w| w.get(k) == Some(&true)),
                    ),
                    // A callee the symbols do not hold (a std module's
                    // member): its `inout` parameters alone are known.
                    None => ArgUse {
                        marked: p.inout,
                        written: p.inout,
                        by_value: !p.inout,
                        ..ArgUse::unbound(path)
                    },
                }
            })
            .collect();
        let Some(lent) = uses.get(i) else {
            return false;
        };
        let task = sig.is_some_and(|s| s.def == Def::Task);
        let syms = self.decls.syms;
        uses.iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .any(|(_, u)| clashes(syms, task, lent, u) || clashes(syms, task, u, lent))
    }

    /// The place the callee writes otherwise, or else reads, that argument
    /// `e`, once marked `&`, would overlap, as D-EXCLUSIVITY names it (`x`,
    /// `Hero.hp`); None where the callee reaches no such place.
    pub(super) fn lent_overlap(&self, e: &Expr<'a>) -> Option<&crate::effects::Lent> {
        let o = self.parenthesized_origin(e.origin);
        let at = crate::effects::SourceRange {
            file: o.file.0 as usize,
            start: o.span.start as usize,
            end: o.span.end as usize,
        };
        self.lent_overlaps.get(&at)
    }

    /// The storage argument `a` names, as exclusivity.rs ▸ arg_path writes
    /// it: an actor's own field after `self`, a constant index `[n]`, any
    /// other `[]`; None for a value that names none.
    fn arg_path(&self, a: &Arg<'a>) -> Option<Vec<String>> {
        match a {
            Arg::Value(e) => self.expr_path(e),
            Arg::Ref(p) => self.place_path(p),
            Arg::Written { value, .. } => self.arg_path(value),
            Arg::Default { .. } | Arg::Missing { .. } => None,
        }
    }

    fn expr_path(&self, e: &Expr<'a>) -> Option<Vec<String>> {
        match &e.kind {
            ExprKind::Name(n) => Some(self.root_path(n, &e.origin)),
            ExprKind::Field(b, f) => {
                let mut p = self.expr_path(b)?;
                p.push(f.text.to_owned());
                Some(p)
            }
            ExprKind::Index(b, ix) => {
                let mut p = self.expr_path(b)?;
                p.push(index_step(ix));
                Some(p)
            }
            _ => None,
        }
    }

    fn place_path(&self, p: &Place<'a>) -> Option<Vec<String>> {
        let PlaceBase::Name(base) = p.base else {
            return None;
        };
        let mut out = self.root_path(base.text, &p.origin);
        for s in &p.segs {
            out.push(match s {
                Seg::Field(f) | Seg::OptField(f) => f.text.to_owned(),
                Seg::Index(e) => index_step(e),
            });
        }
        Some(out)
    }

    /// The path of root name `n` resolved at `origin`: `self` before an
    /// actor's own field written bare, as `self.hp` names it.
    fn root_path(&self, n: &str, origin: &ldh_ir::ast::Origin) -> Vec<String> {
        match self.names.by_origin.get(origin) {
            Some(Res::OwnerField | Res::ActorField) => vec!["self".to_owned(), n.to_owned()],
            _ => vec![n.to_owned()],
        }
    }
}

/// The path step of index `e`: its value for an integer literal.
fn index_step(e: &Expr<'_>) -> String {
    index_text(match e.kind {
        ExprKind::Lit(LitKind::Int, text) => crate::expr::parse_int(text),
        _ => None,
    })
}
