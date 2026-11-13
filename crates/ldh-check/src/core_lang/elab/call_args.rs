//! A call's arguments against its parameters (design part 12 ▸
//! Positions: an argument is `Exactly(parameter type)`, an `&p` argument
//! `place(p)` of exactly the parameter's type, 03:75), and the calls this
//! leaf cannot type yet, as defects after their arguments.

use ldh_diag::Code;
use ldh_ir::ast::{Arg as IrArg, Expr as Typed, ExprKind as TKind, Origin, Type};

use super::super::tree::{Arg, Call, Expr};
use super::calls::Param;
use super::place::Access;
use super::work::Upstream;
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `c`'s arguments, in parameter order, against `params`: each value
    /// `Exactly(parameter type)`, each `&p` exactly its parameter's type, a
    /// left-out one its default's reference. Arguments that bind no
    /// parameter are typed for their own errors; the desugarer reported
    /// theirs (D-ARG-COUNT and kin), so the call stands after them.
    pub(super) fn bound_args(
        &mut self,
        c: &Call<'a>,
        callee: &str,
        params: &[Param],
    ) -> Result<Vec<IrArg>, Reported> {
        let mut why: Option<Reported> = None;
        let mut out = Vec::new();
        // The arguments as written, which a lent chain's remedy counts.
        let written = c
            .args
            .iter()
            .filter(|a| !matches!(a, Arg::Default { .. } | Arg::Missing { .. }))
            .count()
            + c.unbound.len();
        for (a, p) in c.args.iter().zip(params) {
            match self.bound_arg(a, p, (callee, written)) {
                Ok(arg) => out.push(arg),
                Err(w) => why = why.or(Some(w)),
            }
        }
        for a in &c.unbound {
            let _ = self.loose_arg(a);
            why = why.or(Some(Reported::upstream(Upstream::Parser)));
        }
        if c.args.len() != params.len() && why.is_none() {
            why = Some(self.defect(
                c.origin,
                format!("{callee}'s arguments do not match its parameters"),
            ));
        }
        match why {
            Some(w) => Err(w),
            None => Ok(out),
        }
    }

    fn bound_arg(
        &mut self,
        a: &Arg<'a>,
        p: &Param,
        (callee, written): (&str, usize),
    ) -> Result<IrArg, Reported> {
        let Some(ty) = p.ty.clone() else {
            let _ = self.loose_arg(a);
            return Err(self.defect(
                self.arg_origin(a),
                format!("no type for parameter {} of {callee}", p.name),
            ));
        };
        match a {
            Arg::Value(e) if !p.inout => {
                match self.check(e, &Want::Exactly(ty, Site::argument(&p.name, callee))) {
                    Val::Typed(e) => Ok(IrArg::Value(e)),
                    Val::Unknown { why, .. } => Err(why),
                    v => Err(self.defect(v.origin(), "an argument left untyped".to_owned())),
                }
            }
            Arg::Ref(place) if p.inout => {
                if let Some(why) = self.lent_through_chain(place, callee, written) {
                    return Err(why);
                }
                if self.frame.literal.probing {
                    self.probe_ref(place, &ty, callee);
                }
                let place = self.place(place, Access::Write)?;
                if place.ty != ty {
                    return Err(self.inout_mismatch(&ty, &place, &p.name, callee));
                }
                Ok(IrArg::Inout(place))
            }
            Arg::Default { origin, .. } => match p.default {
                Some(of) => Ok(IrArg::Value(Typed {
                    ty,
                    origin: *origin,
                    kind: TKind::Default(of),
                })),
                None => Err(self.defect(*origin, "a default with no owner".to_owned())),
            },
            // D-ARG-COUNT, the desugarer's.
            Arg::Missing { .. } => Err(Reported::upstream(Upstream::Parser)),
            Arg::Written { value, .. } => self.bound_arg(value, p, (callee, written)),
            a => {
                let _ = self.loose_arg(a);
                Err(self.defect(
                    self.arg_origin(a),
                    format!("not yet elaborated: & against parameter {} of {callee}, or a value against an inout one", p.name),
                ))
            }
        }
    }

    /// D-TYPE-MISMATCH for an `&p` argument not exactly its `inout`
    /// parameter's type `want` (08 Revision 74).
    fn inout_mismatch(
        &mut self,
        want: &Type,
        place: &ldh_ir::ast::Place,
        param: &str,
        callee: &str,
    ) -> Reported {
        let (want_text, got) = (self.decls.name(want), self.decls.name(&place.ty));
        let expr = format!("&{}", self.text(place.origin));
        let site = format!("argument {param} of {callee}");
        let d = self
            .catalog(
                Code::TypeMismatch,
                place.origin,
                &[("want", &want_text), ("place", &site), ("got", &got), ("expr", &expr)],
            )
            .with_remedy(format!(
                "pass a place of type {want_text}: inout writes through it, so its type must be exactly the parameter's"
            ));
        self.report(d)
    }

    /// An argument typed for its own errors only.
    pub(super) fn loose_arg(&mut self, a: &Arg<'a>) -> Option<Reported> {
        match a {
            Arg::Value(e) => match self.synth(e) {
                Val::Unknown { why, .. } => Some(why),
                v => {
                    let _ = self.settle(v);
                    None
                }
            },
            Arg::Ref(p) => self.place(p, Access::Read).err(),
            Arg::Written { value, .. } => self.loose_arg(value),
            Arg::Default { .. } | Arg::Missing { .. } => None,
        }
    }

    /// Every argument of `c` typed for its own errors.
    pub(super) fn drop_args(&mut self, c: &Call<'a>) {
        for a in c.args.iter().chain(&c.unbound) {
            let _ = self.loose_arg(a);
        }
    }

    fn arg_origin(&self, a: &Arg<'a>) -> Origin {
        match a {
            Arg::Value(e) => e.origin,
            Arg::Ref(p) => p.origin,
            Arg::Default { origin, .. } => *origin,
            Arg::Written { value, .. } => self.arg_origin(value),
            Arg::Missing { .. } => Origin::hidden(
                ldh_ir::ast::FileId(0),
                ldh_ir::ast::Span { start: 0, end: 0 },
                ldh_ir::ast::Hidden::Implied,
            ),
        }
    }

    /// A defect for a call this leaf cannot type, after its arguments.
    pub(super) fn not_callable(&mut self, c: &Call<'a>, what: &str) -> Val {
        self.drop_args(c);
        let why = self.defect(c.origin, format!("not yet elaborated: {what}"));
        Val::unknown(c.origin, why)
    }
}

/// The value of a written argument (`Written { value: Value(e) }`), or of a
/// plain one.
pub(super) fn written_value<'x, 'a>(a: &'x Arg<'a>) -> Option<&'x Expr<'a>> {
    match a {
        Arg::Value(e) => Some(e),
        Arg::Written { value, .. } => written_value(value),
        _ => None,
    }
}
