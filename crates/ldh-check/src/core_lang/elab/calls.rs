//! Calls (design part 12 ▸ The typed AST 5: positional and complete): a
//! `fn` or `proc` and a record construction, whose arguments the desugarer
//! put in parameter order and filled with defaults' references (▸ The
//! sugar table), each argument `Exactly(parameter type)` worded as
//! `argument p of f`, an `&p` argument exactly its `inout` parameter's
//! type (03:75, no widening); a union variant with a payload; a ring's
//! methods, the ring a place (`Callee::Ring`); and the built-ins
//! (builtin_calls.rs).

use super::call_args::written_value;
use ldh_ir::ast::{
    Arg as IrArg, Call as IrCall, CallableId, Callee as IrCallee, DefaultOf, Expr as Typed,
    ExprKind as TKind, FieldIx, Origin, ParamIx, RecordId, RingOp, Type,
};

use super::super::resolve::Res;
use super::super::tree::{Arg, Call, Callee, Expr, ExprKind, Ident, Place, Seg};
use super::contextual::target;
use super::place::Access;
use super::work::Upstream;
use super::{Elab, Reported, Site, Val, Want};
use crate::symbols::Def;

/// A parameter or field a call binds: its name, type (Error where its
/// written type failed) and whether it is `inout`, and whose default a
/// left-out argument references.
pub(super) struct Param {
    pub name: String,
    pub ty: Option<Type>,
    pub inout: bool,
    pub default: Option<DefaultOf>,
}

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn call(&mut self, c: &Call<'a>, want: &Want) -> Val {
        match &c.callee {
            Callee::Expr(f) => match &f.kind {
                ExprKind::Name(n) => self.named_call(c, n, f.origin, want),
                ExprKind::Builtin(n) => self.builtin_call(c, n, want),
                ExprKind::Field(base, m) => self.member_call(c, base, *m, want),
                ExprKind::Member(Some(v)) => match target(want) {
                    Some((t @ (Type::Union(_) | Type::Choice), _)) => {
                        let t = t.clone();
                        self.variant_call(c, &t, *v)
                    }
                    Some(_) | None => {
                        let why = self.needs_annotation(
                            f.origin,
                            &format!(".{}", v.text),
                            &format!("let a: U = .{}(…)", v.text),
                        );
                        self.drop_args(c);
                        Val::unknown(c.origin, why)
                    }
                },
                _ => self.not_callable(c, "a callee that is no name"),
            },
            Callee::Place(p) => self.place_call(c, p, want),
        }
    }

    /// A callee named bare.
    fn named_call(&mut self, c: &Call<'a>, n: &str, at: Origin, want: &Want) -> Val {
        let res = match self.names.by_origin.get(&at) {
            Some(&r) => r,
            // `Heal(target: 1)` where an `Action` is expected.
            None if let Some(why) = self.bare_member_rule(at, n, want) => {
                self.drop_args(c);
                return Val::unknown(c.origin, why);
            }
            None => {
                let v = self.name(n, at);
                self.drop_args(c);
                return Val::unknown(c.origin, unknown_of(v));
            }
        };
        self.resolved(at, res);
        self.resolved_call(c, n, res, want)
    }

    fn resolved_call(&mut self, c: &Call<'a>, n: &str, res: Res, want: &Want) -> Val {
        match res {
            Res::Item(def @ (Def::Fn | Def::Proc)) => self.declared_call(c, n, def),
            Res::Item(Def::Record) => self.construction(c, n),
            Res::Builtin => {
                let name = crate::builtins::CALLABLES
                    .iter()
                    .copied()
                    .find(|b| *b == n)
                    .unwrap_or("");
                self.builtin_call(c, name, want)
            }
            Res::Unknown => {
                self.drop_args(c);
                Val::unknown(c.origin, Reported::upstream(Upstream::Resolver))
            }
            Res::Item(Def::Task) => self.not_callable(c, "a task called outside await"),
            _ => match self.not_a_callee(c, n, res) {
                Some(v) => v,
                None => self.not_callable(c, "a call of this callee"),
            },
        }
    }

    /// A call whose callee is a place: a call statement's (`f(x)`,
    /// `q.push(x)`), or an awaited task's.
    fn place_call(&mut self, c: &Call<'a>, p: &Place<'a>, want: &Want) -> Val {
        if p.segs.is_empty() {
            let n = match p.base {
                super::super::tree::PlaceBase::Name(id) => id.text,
                _ => return self.not_callable(c, "a hidden callee"),
            };
            let Some(&res) = self.names.by_origin.get(&p.origin) else {
                let v = self.name(n, p.origin);
                self.drop_args(c);
                return Val::unknown(c.origin, unknown_of(v));
            };
            self.resolved(p.origin, res);
            return self.resolved_call(c, n, res, want);
        }
        let Some(Seg::Field(m)) = p.segs.last() else {
            return self.not_callable(c, "a callee that is an index");
        };
        // `m.f(…)` as a statement: the resolver recorded the member at
        // the place (resolve/expr.rs ▸ std_callee).
        if let (super::super::tree::PlaceBase::Name(id), [_]) = (p.base, p.segs.as_slice())
            && let Some(&Res::Item(def)) = self.names.by_origin.get(&p.origin)
            && def.is_callable()
            && let Some((q, def)) = self.decls.syms.std_member(id.text, m.text)
        {
            return self.resolved_call(c, q, Res::Item(def), want);
        }
        // `m.nosuch(…)` as a statement, `m` a std module no local or field
        // hides.
        if let (super::super::tree::PlaceBase::Name(id), [_]) = (p.base, p.segs.as_slice())
            && !self.names.by_origin.contains_key(&p.origin)
            && self.decls.syms.def(id.text) == Some(Def::Module)
            && let Some(why) = self.unknown_std_member(id.text, p.origin, *m)
        {
            self.drop_args(c);
            return Val::unknown(c.origin, why);
        }
        if let Some(v) = self.stream_place_call(c, p, *m, want) {
            return v;
        }
        // Before the ring path: `oam.push(1)` names no ring (review rv68a
        // F6).
        if let Some(v) = self.builtin_place_call(c, p, *m) {
            return v;
        }
        let Some(op) = ring_op(m.text) else {
            if let Some(v) = self.no_method_place(c, p, *m) {
                return v;
            }
            return self.not_callable(c, "a method call");
        };
        // The receiver is the place without its method.
        let access = if op.mutates() {
            Access::Write
        } else {
            Access::Read
        };
        let ring = self.place_upto(p, p.segs.len() - 1, access);
        self.ring_call(c, (op, *m), ring)
    }

    /// `e.m(…)` with an expression callee: a union variant `U.V(…)`, or a
    /// ring's method on a value.
    fn member_call(&mut self, c: &Call<'a>, base: &Expr<'a>, m: Ident<'a>, want: &Want) -> Val {
        if let ExprKind::Name(n) = &base.kind
            && let Some(&res) = self.names.by_origin.get(&base.origin)
        {
            match res {
                Res::Item(Def::Union) => {
                    self.resolved(base.origin, res);
                    let Some(id) = self.decls.unions.id(n) else {
                        return self.not_callable(c, "a union with no id");
                    };
                    return self.variant_call(c, &Type::Union(ldh_ir::ast::UnionId(id)), m);
                }
                Res::Builtin if matches!(*n, "oam" | "bg") => {
                    return self.builtin_member_call(c, base.origin, n, m);
                }
                Res::Item(Def::Rng) if m.text == "rand" => {
                    self.resolved(base.origin, res);
                    return self.stream_rand(c, n, want);
                }
                Res::Item(def @ (Def::Rng | Def::Raster | Def::Event)) => {
                    self.resolved(base.origin, res);
                    return self.no_member_call(c, n, def, m);
                }
                Res::Item(Def::Module | Def::Imported) => {
                    return match self.std_member_of(base, m.text) {
                        Some((q, def)) => self.resolved_call(c, q, Res::Item(def), want),
                        None => match self.unknown_std_member(n, base.origin, m) {
                            Some(why) => {
                                self.drop_args(c);
                                Val::unknown(c.origin, why)
                            }
                            None => self.not_callable(c, "a std module's member"),
                        },
                    };
                }
                _ => {}
            }
        }
        let _ = want;
        if let Some(v) = self.unknown_receiver(c, base) {
            return v;
        }
        let Some(op) = ring_op(m.text) else {
            return self.no_ring_method(c, base, m);
        };
        if self.in_chain(base) {
            return self.chain_call(c, (op, m), base);
        }
        let b = self.synth(base);
        let ring = match b {
            Val::Typed(e) => match as_place(e) {
                // The receiver was typed as a read; a mutating method
                // writes it (review rv46 M1).
                Some(p) if op.mutates() => self.receiver_written(&p, base.origin).map(|()| p),
                Some(p) => Ok(p),
                None => Err(self.defect(
                    c.origin,
                    "a ring method on a value no place holds".to_owned(),
                )),
            },
            Val::Unknown { why, .. } => Err(why),
            v => Err(self.defect(v.origin(), "a ring left untyped".to_owned())),
        };
        self.ring_call(c, (op, m), ring)
    }

    /// `b?.hist.pop()` in an expression (rulings ▸ Sixty-first round 4): the
    /// ring a place through the chain's optional reference, the call run
    /// only when that reference names a live actor, its value made
    /// optional as a chain's is (`ExprKind::ChainCall`).
    fn chain_call(&mut self, c: &Call<'a>, op: (RingOp, Ident<'a>), base: &Expr<'a>) -> Val {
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
    fn ring_call(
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

    /// A `fn` or `proc` call, its arguments in parameter order.
    pub(super) fn declared_call(&mut self, c: &Call<'a>, n: &str, def: Def) -> Val {
        let (Some(id), Some(sig)) = (self.decls.callables.id(n), self.decls.syms.callable(n))
        else {
            return self.imported_call(c, n);
        };
        let id = CallableId(id);
        let params: Vec<Param> = sig
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| Param {
                name: p.name.to_owned(),
                // A written type that failed, its declaration's report
                // (bodies.rs ▸ callable_frame): poison (call_args.rs).
                ty: self.decls.param_ty(n, i, &p.ty).or(Some(Type::Error)),
                inout: p.marked,
                default: Some(DefaultOf::Param(id, ParamIx(i as u32))),
            })
            .collect();
        let ret = match &sig.ret {
            crate::ty::Ty::Unit => Some(Type::Unit),
            t => self.decls.ty(t),
        };
        let Some(ret) = ret else {
            self.drop_args(c);
            let why = self.defect(c.origin, format!("no type for the result of {n}"));
            return Val::unknown(c.origin, why);
        };
        let callee = match def {
            Def::Fn => IrCallee::Fn(id),
            Def::Task => IrCallee::Task(id),
            _ => IrCallee::Proc(id),
        };
        let name = c.name.clone().unwrap_or_else(|| n.to_owned());
        match self.bound_args(c, &name, &params) {
            Ok(args) => Val::Typed(Typed {
                ty: ret,
                origin: c.origin,
                kind: TKind::Call(IrCall { callee, args }),
            }),
            // Its type is the declared result whatever its arguments, so
            // what meets it is judged (part 12 ▸ Unknown is poison).
            Err(why) => Val::Typed(self.error_expr_of(c.origin, ret, why)),
        }
    }

    /// A record construction `R(…)`, every field in declaration order.
    fn construction(&mut self, c: &Call<'a>, n: &str) -> Val {
        // A record `use std.m { R }` brought is the module's `m.R` (review
        // rv52 F6).
        let n = match self.imported_member(n) {
            Some((q, Def::Record)) => q,
            _ => n,
        };
        let (Some(id), Some(fields)) = (self.decls.records.id(n), self.decls.syms.records.get(n))
        else {
            return self.not_callable(c, "a record with no fields");
        };
        let record = RecordId(id);
        let params: Vec<Param> = fields
            .iter()
            .enumerate()
            .map(|(i, f)| Param {
                name: f.name.to_owned(),
                // A written type that failed, its declaration's report
                // (program_decls.rs): poison (call_args.rs).
                ty: self.decls.ty(&f.ty).or(Some(Type::Error)),
                inout: false,
                default: Some(DefaultOf::Field(record, FieldIx(i as u32))),
            })
            .collect();
        let name = c.name.clone().unwrap_or_else(|| n.to_owned());
        match self.bound_args(c, &name, &params) {
            Ok(args) => {
                let fields = args
                    .into_iter()
                    .filter_map(|a| match a {
                        IrArg::Value(e) => Some(e),
                        IrArg::Inout(_) => None,
                    })
                    .collect();
                Val::Typed(Typed {
                    ty: Type::Record(record),
                    origin: c.origin,
                    kind: TKind::Record { record, fields },
                })
            }
            Err(why) => Val::Typed(self.error_expr_of(c.origin, Type::Record(record), why)),
        }
    }

    /// Union variant `v` of `t` with its payload, written arguments bound
    /// to its fields: positional, then by label.
    fn variant_call(&mut self, c: &Call<'a>, t: &Type, v: Ident<'a>) -> Val {
        let tname = self.decls.name(t);
        let Some((ix, fields)) = self.decls.variant(t, v.text) else {
            self.drop_args(c);
            let at = super::members::ident_origin(c.origin, v.span);
            return self.no_member(t, &tname, v, at);
        };
        if self.payload_call_rules(c.origin, t, v.text) {
            self.drop_args(c);
            return Val::Typed(self.error_expr_of(c.origin, t.clone(), Reported::issued()));
        }
        let callee = format!("{tname}.{}", v.text);
        let mut slots: Vec<Option<&Arg<'a>>> = fields.iter().map(|_| None).collect();
        for (i, a) in c.args.iter().enumerate() {
            let slot = match a {
                Arg::Written { label: Some(l), .. } => {
                    fields.iter().position(|(n, _)| *n == l.text)
                }
                _ => Some(i),
            };
            match slot.filter(|s| *s < slots.len() && slots[*s].is_none()) {
                Some(s) => slots[s] = Some(a),
                None => {
                    self.drop_args(c);
                    let why = self.defect(
                        c.origin,
                        format!("not yet elaborated: the binding errors of {callee}'s payload"),
                    );
                    return Val::unknown(c.origin, why);
                }
            }
        }
        let mut payload = Vec::new();
        // Each field's value is judged, a refused one standing for the
        // payload once all are (as a call's arguments are).
        let mut refused = None;
        for (i, ((name, ty), slot)) in fields.iter().zip(slots).enumerate() {
            if slot.is_none()
                && let Some(d) = self.decls.payload_default(t, ix, i, c.origin)
            {
                payload.push(d);
                continue;
            }
            let (Some(a), Some(ty)) = (slot, ty) else {
                self.drop_args(c);
                let why = self.defect(
                    c.origin,
                    format!("not yet elaborated: field {name} of {callee} left out or untyped"),
                );
                return Val::unknown(c.origin, why);
            };
            let Some(e) = written_value(a) else {
                return self.not_callable(c, "an & payload");
            };
            match self.check(e, &Want::Exactly(ty.clone(), Site::argument(name, &callee))) {
                Val::Typed(e) => payload.push(e),
                Val::Unknown { why, .. } => {
                    refused.get_or_insert(why);
                }
                v => {
                    let why = self.defect(v.origin(), "a payload left untyped".to_owned());
                    return Val::unknown(c.origin, why);
                }
            }
        }
        if let Some(why) = refused {
            return Val::Typed(self.error_expr_of(c.origin, t.clone(), why));
        }
        Val::Typed(Typed {
            ty: t.clone(),
            origin: c.origin,
            kind: TKind::Variant {
                variant: ix,
                payload,
            },
        })
    }
}

fn ring_op(m: &str) -> Option<RingOp> {
    Some(match m {
        "push" => RingOp::Push,
        "pop" => RingOp::Pop,
        "top" => RingOp::Top,
        "size" => RingOp::Size,
        "clear" => RingOp::Clear,
        _ => return None,
    })
}

/// The Reported of an Unknown name's value.
fn unknown_of(v: Val) -> Reported {
    match v {
        Val::Unknown { why, .. } => why,
        _ => unreachable!("an unresolved name is Unknown"),
    }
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
fn as_place(e: Typed) -> Option<ldh_ir::ast::Place> {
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
