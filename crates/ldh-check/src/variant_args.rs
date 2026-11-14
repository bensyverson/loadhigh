//! A union variant's payload, `.Fight(target: t)` or `Action.Fight(…)`
//! (03 ▸ Unions): its arguments are typed against the variant's fields
//! they bind (arg_binding.rs), and a value of the wrong kind is
//! D-TYPE-MISMATCH, as a call's are (args.rs). The rules on how a payload
//! binds (D-ARG-ORDER, D-ARG-TWICE, D-UNKNOWN-NAME for a label, D-ARG-COUNT
//! for a call's) are the elaborator's (payload_rules.rs,
//! elab/payload_checks.rs), and so is D-ARG-COUNT for `.Move` written as
//! a value with no payload where a field has no default
//! (elab/union_compare.rs).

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
        let variant = self.variant_fields(want, name);
        let args: Vec<Arg<'a>> = c.args().collect();
        let Some((_, fields)) = variant else {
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
        for (i, a) in args.iter().enumerate() {
            match (a.place(), a.value()) {
                (Some(p), _) => {
                    self.place(p, false);
                }
                (None, Some(v)) => {
                    let field = param_for(&fields, &args, i).map(|(_, f)| f);
                    let want = field.map_or(Ty::Unknown, |f| f.ty.clone());
                    let got = self.expr_expecting(v, &want);
                    if field.is_some() {
                        self.refused_value(&want, &got, v);
                    }
                }
                _ => {}
            }
        }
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

    /// A variant of union `u` as a remedy writes it: the first that needs
    /// no payload (`Back`), else the first with its payload's fields that
    /// have no default (`Pick(index: …)`), since a payload variant written
    /// bare is D-ARG-COUNT (review rv13 M4).
    pub(crate) fn union_example(&self, u: &str) -> Option<String> {
        let vs = self.syms.unions.get(u)?;
        if let Some(v) = vs.iter().find(|v| v.fields.iter().all(|f| f.defaulted)) {
            return Some(v.name.to_string());
        }
        let v = vs.first()?;
        let fields: Vec<String> = v
            .fields
            .iter()
            .filter(|f| !f.defaulted)
            .map(|f| format!("{}: …", f.name))
            .collect();
        Some(format!("{}({})", v.name, fields.join(", ")))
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
