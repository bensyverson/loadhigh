//! Arguments against parameters: each argument is typed against the
//! parameter it binds, by label or else by position, so an implicit member
//! there has its expected type (rulings ▸ Twenty-fifth round 1), and a value
//! of the wrong kind is D-TYPE-MISMATCH (rulings ▸ Twenty-fourth round 3).

use ldh_syntax::ast::Arg;

use crate::check::Checker;
use crate::symbols::{Def, FieldSig};
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The parameters a call to `name` binds: a callable's, or a record's
    /// fields for a construction; None for anything else (a built-in, a
    /// `std` member, a local), whose arguments have no expected type here.
    pub fn params_of(&self, name: &str) -> Option<Vec<FieldSig<'a>>> {
        if self.local(name).is_some() || self.owner_field(name).is_some() {
            return None;
        }
        match self.syms.def(name)? {
            d if d.is_callable() => self.syms.callable(name).map(|c| c.params.clone()),
            Def::Record => self.syms.records.get(name).cloned(),
            _ => None,
        }
    }

    /// The parameter argument `i` (`a`) binds: the one its label names, or
    /// else the one at its position.
    fn param_for<'p>(params: &'p [FieldSig<'a>], i: usize, a: Arg<'a>) -> Option<&'p FieldSig<'a>> {
        match a.label() {
            Some(l) => params.iter().find(|p| p.name == l.text),
            None => params.get(i),
        }
    }

    /// Types the arguments of a call to `callee`, whose parameters are
    /// `params` (None: no expected types), reporting D-TYPE-MISMATCH for a
    /// value argument of the wrong kind. An `inout` argument is a place,
    /// typed as one.
    pub fn typed_args(
        &mut self,
        callee: &str,
        params: Option<&[FieldSig<'a>]>,
        args: &[Arg<'a>],
    ) -> Vec<Ty> {
        let mut out = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            if let Some(p) = a.place() {
                out.push(self.place(p, false));
                continue;
            }
            let Some(v) = a.value() else {
                out.push(Ty::Unknown);
                continue;
            };
            let param = params.and_then(|ps| Self::param_for(ps, i, *a));
            let want = param.map_or(Ty::Unknown, |p| p.ty.clone());
            let got = self.expr_expecting(v, &want);
            if let Some(p) = param {
                let place = format!("argument {} of {callee}", p.name);
                self.check_mismatch(&want, &got, v, &place);
            }
            out.push(got);
        }
        out
    }
}
