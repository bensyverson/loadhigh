//! A pool parameter's type, `into: pool G` (03 ▸ Pool parameters; rulings
//! ▸ Twenty-eighth round 6): the live actors of its kind or protocol, typed
//! as a declared pool is (expr.rs ▸ def_value), so `any(into, it.hp == 1)`
//! types `it` as the element (review rv56 F5). Only a pool stands there:
//! an actor reference or an array of them is D-TYPE-MISMATCH, as the
//! elaborator judges it (review rv59 S1).

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, Name};

use crate::check::Checker;
use crate::symbols::Symbols;
use crate::ty::Ty;

impl Symbols<'_> {
    /// `pool PATH`'s type: an array of unknown length of the kind or
    /// protocol it names; Unknown for a path naming neither, which the
    /// elaborator reports (elab/pool_params.rs).
    pub(crate) fn pool_param_type(&self, path: &[Name<'_>]) -> Ty {
        let [one] = path else {
            return Ty::Unknown;
        };
        match self.named_type(one.text) {
            Some(t @ (Ty::Kind(_) | Ty::Protocol(_))) => Ty::Array(Box::new(t), None),
            _ => Ty::Unknown,
        }
    }
}

/// D-POOL-TYPE-PLACE's remedy for local `name`, which both checkers give:
/// the body already reaches the pool, by its name or its parameter.
pub(crate) fn local_pool_remedy(name: &str) -> String {
    format!("name the pool itself where {name} is used: a pool is passed, never kept")
}

/// Whether `t` is a pool's type: the live actors of a kind or protocol,
/// whose number is known only at run time.
pub(crate) fn is_pool(t: &Ty) -> bool {
    matches!(t, Ty::Array(e, None) if matches!(**e, Ty::Kind(_) | Ty::Protocol(_)))
}

impl<'a> Checker<'a, '_> {
    /// D-POOL-TYPE-PLACE at `binder`, a `let` or `var` (`keyword`) whose
    /// type `ty`, written or inferred, is a pool: a pool can be a
    /// parameter's type only, so it never outlives the call it was passed
    /// to (03 ▸ Pool parameters; rulings ▸ Seventieth round 2: `let p =
    /// into` is refused as `let p: pool Rock = into` is).
    pub(crate) fn pool_local(&mut self, keyword: &str, binder: Option<Name<'a>>, ty: &Ty) {
        let (Some(b), Ty::Array(e, None)) = (binder, ty) else {
            return;
        };
        let (Ty::Kind(kind) | Ty::Protocol(kind)) = &**e else {
            return;
        };
        let top = matches!(self.owner, crate::check::Owner::Top);
        let place = if top { keyword } else { "local" };
        let args = [("place", place), ("name", b.text), ("kind", kind.as_str())];
        let d = self.diagnostic(Code::PoolTypePlace, b.token.start, b.token.end(), &args);
        let d = if top {
            d
        } else {
            d.with_remedy(local_pool_remedy(b.text))
        };
        self.out.diags.push(d);
    }

    /// D-TYPE-MISMATCH where a pool is expected (`want`, a pool
    /// parameter's type) and `got`, the type of value `e`, is a known type
    /// that is no pool; whether it reported. A pool of another kind is
    /// left to check_mismatch, which compares the elements.
    pub(crate) fn no_pool_argument(
        &mut self,
        want: &Ty,
        got: &Ty,
        e: Expr<'a>,
        place: &str,
    ) -> bool {
        if !is_pool(want) || is_pool(got) || matches!(got, Ty::Unknown | Ty::Unit) {
            return false;
        }
        let (start, end) = e.syntax().range();
        let want_text = want.to_string();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want_text),
                    ("place", place),
                    ("got", &got.to_string()),
                    ("expr", e.syntax().text()),
                ],
            )
            .with_remedy(format!(
                "write a value of {want_text}, or change the declaration"
            ));
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }
}
