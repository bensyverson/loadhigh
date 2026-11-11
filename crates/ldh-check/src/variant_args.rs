//! A union variant's payload, `.Fight(target: t)` or `Action.Fight(…)`
//! (03 ▸ Unions): its arguments bind to the variant's fields as a call's
//! bind to its parameters (arg_binding.rs), and are checked as a call's
//! are (args.rs): D-TYPE-MISMATCH for a value of the wrong kind,
//! D-UNKNOWN-NAME for a label naming no field, D-ARG-COUNT for a field
//! left unbound or an argument too many. Also D-ARG-COUNT for `Act.Idle()`,
//! parentheses on a variant that has no payload, and for `.Move` written
//! as a value with no payload where a field has no default (a pattern or
//! an `is` test needs none, 03 ▸ Unions).

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, CallExpr, Expr, Name, Node};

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
        let variant = self.variant_fields(want, name);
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
        if fields.is_empty() && args.is_empty() {
            self.parens_on_bare_variant(c, &callee);
            return;
        }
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

    /// Variant `name` of the union `want` names, as `Union.name`, with its
    /// payload's fields; None where it is not a known variant.
    fn variant_fields(
        &self,
        want: &Ty,
        name: Option<Name<'a>>,
    ) -> Option<(String, Vec<crate::symbols::FieldSig<'a>>)> {
        let (Some(Members::Union(u)), Some(n)) = (Members::of(want), name) else {
            return None;
        };
        let v = self.syms.unions.get(u)?.iter().find(|v| v.name == n.text)?;
        Some((format!("{u}.{}", n.text), v.fields.clone()))
    }

    /// D-ARG-COUNT for `Act.Idle()`: the variant has no payload, so it is
    /// written without parentheses.
    fn parens_on_bare_variant(&mut self, c: CallExpr<'a>, callee: &str) {
        let written = c.callee().map_or(callee, |e| e.syntax().text());
        let remedy = format!("write {written}, without parentheses");
        let (start, end) = c.syntax().range();
        let d = self
            .diagnostic(
                Code::ArgCount,
                start,
                end,
                &[
                    ("callee", callee),
                    ("takes", "no payload"),
                    ("passes", "an empty ()"),
                ],
            )
            .with_remedy(remedy);
        self.out.diags.push(d);
    }

    /// `.Move` or `Act.Move` as a value, at `node`: D-ARG-COUNT naming the
    /// payload's fields that have no default, as `.Move()` would be. A
    /// variant whose every field has a default is whole bare.
    pub(crate) fn bare_variant_value(&mut self, node: Node<'a>, want: &Ty, name: Name<'a>) {
        if self.quiet_payload {
            return;
        }
        if let Some((callee, fields)) = self.variant_fields(want, Some(name))
            && !fields.is_empty()
        {
            self.arg_count(node, &callee, &fields, &[]);
        }
    }

    /// Types `e` against `want` with [`Checker::quiet_payload`] set.
    pub(crate) fn expr_quietly(&mut self, e: Expr<'a>, want: &Ty) -> Ty {
        let was = std::mem::replace(&mut self.quiet_payload, true);
        let ty = self.expr_expecting(e, want);
        self.quiet_payload = was;
        ty
    }

    /// The union `Q` when `f` is `Q.V` and `Q` names a union here (not a
    /// local or field named like it).
    pub(crate) fn qualifying_union(&self, f: ldh_syntax::ast::FieldExpr<'a>) -> Option<&'a str> {
        let Some(Expr::Name(n)) = f.base() else {
            return None;
        };
        let q = n.name()?.text;
        let shadowed = self.local(q).is_some() || self.owner_field(q).is_some();
        (!shadowed && self.syms.def(q) == Some(Def::Union)).then_some(q)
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
