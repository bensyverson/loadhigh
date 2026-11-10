//! A union variant's payload, `.Fight(target: t)` or `Action.Fight(…)`
//! (03 ▸ Unions): its arguments bind to the variant's fields as a call's
//! bind to its parameters (arg_binding.rs), and are checked as a call's
//! are (args.rs): D-TYPE-MISMATCH for a value of the wrong kind,
//! D-UNKNOWN-NAME for a label naming no field, D-ARG-COUNT for a field
//! left unbound or an argument too many.

use ldh_syntax::ast::{Arg, CallExpr, Expr, Name};

use crate::arg_binding::param_for;
use crate::check::Checker;
use crate::implicit::Members;
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Types and checks a variant's payload arguments against the fields
    /// of variant `name` of the union `want` names. Where that is not a
    /// known variant, each argument is typed with no expectation.
    pub(crate) fn variant_args(&mut self, c: CallExpr<'a>, want: &Ty, name: Option<Name<'a>>) {
        let variant = match (Members::of(want), name) {
            (Some(Members::Union(u)), Some(n)) => self
                .syms
                .unions
                .get(u)
                .and_then(|vs| vs.iter().find(|v| v.name == n.text))
                .map(|v| (format!("{u}.{}", n.text), v.fields.clone())),
            _ => None,
        };
        let args: Vec<Arg<'a>> = c.args().collect();
        let Some((callee, fields)) = variant else {
            for a in &args {
                match (a.place(), a.value()) {
                    (Some(p), _) => {
                        self.place(p, false);
                    }
                    (None, Some(v)) => {
                        self.expr_expecting(v, &Ty::Unknown);
                    }
                    _ => {}
                }
            }
            return;
        };
        self.arg_binding(&callee, &fields, &args);
        for (i, a) in args.iter().enumerate() {
            self.label(&callee, &fields, *a);
            match (a.place(), a.value()) {
                (Some(p), _) => {
                    self.place(p, false);
                }
                (None, Some(v)) => {
                    let field = param_for(&fields, &args, i).map(|(_, f)| f);
                    let want = field.map_or(Ty::Unknown, |f| f.ty.clone());
                    let got = self.expr_expecting(v, &want);
                    if let Some(f) = field {
                        let place = format!("argument {} of {callee}", f.name);
                        self.check_mismatch(&want, &got, v, &place);
                    }
                }
                _ => {}
            }
        }
        self.arg_count(c.syntax(), &callee, &fields, &args);
    }

    /// `Action.Heal(target: t)`: a variant written with its union's name,
    /// its payload bound and typed as `.Heal(target: t)`'s is (03 ▸ Unions:
    /// written like an enum member), the variant checked as `Action.Run`
    /// is. Of the union's type; None when the callee is not `Union.name`
    /// (a local or field named like the union hides it).
    pub fn qualified_variant_call(&mut self, c: CallExpr<'a>) -> Option<Ty> {
        let Some(Expr::Field(f)) = c.callee() else {
            return None;
        };
        let (Some(Expr::Name(n)), Some(variant)) = (f.base(), f.name()) else {
            return None;
        };
        let union = n.name()?.text;
        if self.local(union).is_some()
            || self.owner_field(union).is_some()
            || self.syms.def(union) != Some(Def::Union)
        {
            return None;
        }
        let key = self.key(n.0);
        self.out
            .resolutions
            .insert(key, Resolution::Item(Def::Union));
        let ty = self.qualified_member(Def::Union, union, variant);
        self.variant_args(c, &ty, Some(variant));
        Some(ty)
    }
}
