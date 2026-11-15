//! A ring's method calls (`q.push(x)`, `b?.hist.pop()`): the ring as an
//! `inout` place, then the method's value, and the places a typed read stands
//! for (called by calls.rs).

use ldh_ir::ast::{
    Arg as IrArg, Call as IrCall, Callee as IrCallee, Expr as Typed, ExprKind as TKind, RingOp,
    Type,
};

use super::super::tree::{Call, Expr, Ident};
use super::call_args::written_value;
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `b?.hist.pop()` in an expression (rulings ▸ Sixty-first round 4): the
    /// ring a place through the chain's optional reference, the call run
    /// only when that reference names a live actor, its value made
    /// optional as a chain's is (`ExprKind::ChainCall`).
    pub(super) fn chain_call(
        &mut self,
        c: &Call<'a>,
        op: (RingOp, Ident<'a>),
        base: &Expr<'a>,
    ) -> Val {
        let ring = match self.synth(base) {
            Val::Typed(e) => match chain_place(e) {
                Some(p) => Ok(p),
                None => Err(self.defect(
                    c.origin,
                    "not yet elaborated: a ring method through a chain that reaches no actor field"
                        .to_owned(),
                )),
            },
            Val::Unknown { why, .. } => Err(why),
            v => Err(self.defect(v.origin(), "a ring left untyped".to_owned())),
        };
        match self.ring_call(c, op, ring) {
            Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Call(call),
            }) => Val::Typed(Typed {
                ty: match ty {
                    Type::Unit => Type::Unit,
                    t => super::members::optional(t),
                },
                origin,
                kind: TKind::ChainCall(call),
            }),
            v => v,
        }
    }

    /// A ring method's call: the ring as an `inout` place, then `push`'s
    /// value, `Exactly(element type)`.
    pub(super) fn ring_call(
        &mut self,
        c: &Call<'a>,
        (op, m): (RingOp, Ident<'a>),
        ring: Result<ldh_ir::ast::Place, Reported>,
    ) -> Val {
        let ring = match ring {
            Ok(r) => r,
            Err(why) => {
                self.drop_args(c);
                return Val::unknown(c.origin, why);
            }
        };
        let Type::Ring(elem, _) = ring.ty.clone() else {
            self.drop_args(c);
            let why = self.no_such_method(&ring.ty, m);
            return Val::unknown(c.origin, why);
        };
        let mut args = vec![IrArg::Inout(ring)];
        let values: Vec<&Expr<'a>> = c.args.iter().filter_map(written_value).collect();
        let ty = match op {
            RingOp::Push => {
                let Some(v) = values.first() else {
                    return self.not_callable(c, "a push with no value");
                };
                // As ring_method.rs ▸ pushed_variant words it: a mismatch
                // "in argument of q.push", a literal's range "in q.push".
                let callee = self.text(c.origin).split('(').next().unwrap_or("").trim();
                let site = Site {
                    place: format!("argument of {callee}"),
                    range: callee.to_owned(),
                    ..Site::argument("v", "push")
                };
                match self.check(v, &Want::Exactly((*elem).clone(), site)) {
                    Val::Typed(e) => args.push(IrArg::Value(e)),
                    Val::Unknown { why, .. } => return Val::unknown(c.origin, why),
                    v => {
                        let why = self.defect(v.origin(), "a pushed value left untyped".to_owned());
                        return Val::unknown(c.origin, why);
                    }
                }
                Type::Unit
            }
            RingOp::Pop | RingOp::Top => Type::Optional(elem),
            RingOp::Size => Type::U8,
            RingOp::Clear => Type::Unit,
        };
        Val::Typed(Typed {
            ty,
            origin: c.origin,
            kind: TKind::Call(IrCall {
                callee: IrCallee::Ring(op),
                args,
            }),
        })
    }
}

pub(super) fn ring_op(m: &str) -> Option<RingOp> {
    Some(match m {
        "push" => RingOp::Push,
        "pop" => RingOp::Pop,
        "top" => RingOp::Top,
        "size" => RingOp::Size,
        "clear" => RingOp::Clear,
        _ => return None,
    })
}

/// A chain's typed read (`b?.hist`, `a?.r.xs[1]`) as the place it reaches
/// when every link is present: each node's type without the chain's
/// optional, the first field of an actor a `PlaceBase::ActorField` whose
/// actor is the optional reference itself. None for a chain that reaches
/// no actor's field.
fn chain_place(e: Typed) -> Option<ldh_ir::ast::Place> {
    use ldh_ir::ast::{Place as P, PlaceBase as B};
    let plain = |t: Type| match t {
        Type::Optional(inner) => *inner,
        t => t,
    };
    let reference = |t: &Type| {
        matches!(t, Type::Kind(_) | Type::Protocol(_))
            || matches!(t, Type::Optional(i) if matches!(**i, Type::Kind(_) | Type::Protocol(_)))
    };
    let ty = plain(e.ty);
    match e.kind {
        TKind::OptField { base, field } | TKind::Field { base, field } if reference(&base.ty) => {
            Some(P::base(ty, e.origin, B::ActorField { actor: base, field }))
        }
        TKind::Field { base, field } => Some(chain_place(*base)?.field(field, ty)),
        TKind::Index { base, index } => Some(chain_place(*base)?.index(*index, ty)),
        _ => None,
    }
}

/// A typed read of a place (a name, its fields and indexes) as that place.
pub(super) fn as_place(e: Typed) -> Option<ldh_ir::ast::Place> {
    use ldh_ir::ast::{Place as P, PlaceBase as B};
    match e.kind {
        TKind::Name(n) => Some(P::base(e.ty, e.origin, B::Name(n))),
        TKind::Field { base, field } => {
            if matches!(base.ty, Type::Kind(_) | Type::Protocol(_)) {
                return Some(P::base(
                    e.ty,
                    e.origin,
                    B::ActorField { actor: base, field },
                ));
            }
            Some(as_place(*base)?.field(field, e.ty))
        }
        TKind::Index { base, index } => Some(as_place(*base)?.index(*index, e.ty)),
        _ => None,
    }
}
