//! Optional chaining (03 ▸ Optional references; rulings ▸ Fifty-first
//! round 12 to 16; the optional-chaining design ▸ P11): `a?.f` evaluates
//! to `none` when `a` is absent and to the plain value when it is there,
//! so no new value kind is needed. The members and indexes after a link
//! are evaluated only when it is there; `a ?? d` evaluates `d` only when
//! `a` is none. A write or call statement through a chain arrives as the
//! desugarer's `if let` per link (`Sugar::ChainWrite`), which stmts.rs
//! runs as any `if`.
//!
//! A chain's `none` is the interpreter's one `none`, `Val::Actor(None)`,
//! whatever the chain's type, except an `Anim?`, whose none is the `u8` 0
//! an actor's `anim` holds (forms.rs ▸ `ExprKind::None`). The checker
//! refuses every use of a chain's value but a test of it (D-OPTIONAL-
//! RESULT), so a none reaches only `if let`, `guard let`, `match`, `??`,
//! `==` and `!=`; arithmetic on an optional, present or not, stops with
//! [`OPTIONAL_VALUE`].

use ldh_ir::ast::{self, Arg, Callee, ExprKind, PlaceBase, Type};
use ldh_tables::{Scalar, Value};

use crate::error::{OPTIONAL_VALUE, R, Unsupported};
use crate::exec::Exec;
use crate::trail::Env;
use crate::value::{MISTYPED, Val};

/// The `none` of optional type `ty`, as a chain gives it.
pub(crate) fn none_of(ty: &Type) -> Val {
    match ty {
        Type::Optional(inner) if matches!(**inner, Type::Anim(_)) => {
            Val::Num(Value::new(0, Scalar::U8))
        }
        _ => Val::Actor(None),
    }
}

/// Whether `e` stands in a chain: a `?.` link, or a member or index of
/// one (the elaborator's `in_chain`; a parenthesized chain is refused, so
/// the typed AST need not keep parentheses).
pub(crate) fn chained(e: &ast::Expr) -> bool {
    let mut at = e;
    loop {
        match &at.kind {
            ExprKind::OptField { .. } | ExprKind::OptAlive(_) | ExprKind::ChainCall(_) => {
                return true;
            }
            ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => at = base,
            _ => return false,
        }
    }
}

/// [`OPTIONAL_VALUE`] when either operand of an operator other than `==`
/// and `!=` is of an optional type, which no checked tree holds.
#[inline(never)]
pub(crate) fn plain_operands(lhs: &Type, rhs: Option<&Type>, at: &str) -> R<()> {
    let optional = |t: &Type| matches!(t, Type::Optional(_));
    if optional(lhs) || rhs.is_some_and(optional) {
        return Err(Unsupported::new(OPTIONAL_VALUE, at).into());
    }
    Ok(())
}

impl<'a> Exec<'_, 'a> {
    /// Whether `v`, a value of optional type `ty`, is none: a reference
    /// that names no live actor (a freed or reused slot reads as none, as
    /// `if let` reads it), or an `Anim?`'s 0.
    pub(crate) fn absent(&self, v: &Val, ty: &Type) -> R<bool> {
        Ok(match v {
            Val::Actor(r) => self.world.present(*r)?.is_none(),
            Val::Num(n) => {
                n.raw() == 0 && matches!(ty, Type::Optional(i) if matches!(**i, Type::Anim(_)))
            }
            _ => false,
        })
    }

    /// Whether `b`, the base of a member or index just evaluated to `v`,
    /// is a chain whose value is none: the member or index is then none
    /// too, and is not evaluated.
    #[inline(never)]
    pub(crate) fn chain_absent(&self, b: &ast::Expr, v: &Val) -> R<bool> {
        Ok(chained(b) && self.absent(v, &b.ty)?)
    }

    /// `a?.f`, `r?.alive`, `a ?? d` and a call through a chain (`b?.hist.
    /// pop()`), each nesting an expression, weighed as a form (form ▸
    /// FORM_WEIGHT).
    #[inline(never)]
    pub(crate) fn chain_form(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        match &e.kind {
            ExprKind::OptField { base: b, field } => {
                let v = self.value(b, env, base)?;
                if self.absent(&v, &b.ty)? {
                    return Ok(none_of(&e.ty));
                }
                self.field_of(v, &b.ty, *field, env, self.text(&e.origin))
            }
            ExprKind::OptAlive(r) => match self.value(r, env, base)? {
                Val::Actor(r) => match self.world.present(r)? {
                    Some(r) => self.alive(Some(r)),
                    None => Ok(none_of(&e.ty)),
                },
                _ => Err(Unsupported::new(MISTYPED, self.text(&e.origin)).into()),
            },
            ExprKind::Coalesce { value, default } => {
                let v = self.value(value, env, base)?;
                if self.absent(&v, &value.ty)? {
                    self.value(default, env, base)
                } else {
                    Ok(v)
                }
            }
            ExprKind::ChainCall(c) => self.chain_call(c, e, env, base),
            _ => unreachable!("form sends only chain forms"),
        }
    }

    /// A ring call through a chain: none when the reference its receiver
    /// is a field of names no live actor, else the call. The receiver is
    /// the call's first argument (`Callee::Ring`), whose place's actor is
    /// the chain's optional reference, read once here and handed to the
    /// call (ring.rs), never evaluated again.
    fn chain_call(
        &mut self,
        c: &'a ast::Call,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<Val> {
        let Some(Arg::Inout(ast::Place {
            base: PlaceBase::ActorField { actor, .. },
            ..
        })) = c.args.first()
        else {
            return Err(Unsupported::new(MISTYPED, self.text(&e.origin)).into());
        };
        let r = self.value(actor, env, base)?;
        if self.absent(&r, &actor.ty)? {
            return Ok(none_of(&e.ty));
        }
        let (Callee::Ring(_), Val::Actor(Some(r))) = (c.callee, r) else {
            return Err(Unsupported::new(MISTYPED, self.text(&e.origin)).into());
        };
        self.ring_call(c, &e.ty, Some(r), env, base, self.text(&e.origin))
    }
}
