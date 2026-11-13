//! A pool parameter's type, `into: pool G` (03 ▸ Pool parameters; rulings
//! ▸ Twenty-eighth round 6): the live actors of its kind or protocol, typed
//! as a declared pool is (expr.rs ▸ def_value), so `any(into, it.hp == 1)`
//! types `it` as the element (review rv56 F5).

use ldh_syntax::ast::Name;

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
