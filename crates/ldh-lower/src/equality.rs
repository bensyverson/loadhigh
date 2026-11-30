//! Branches and values the composite and reference forms bring (patterns.md
//! Errata 39, 40): `==` and `!=` of records, vectors and arrays a leaf at a time
//! (C14 per leaf), a condition stored as 1 or 0 by its branch, and a `for`
//! item (or `it`) read as a reference.

use ldh_ir::ast::{self, BinaryOp, ExprKind, Name};
use ldh_ir::lir::{BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::{BinOp, Scalar};

use crate::LowerError;
use crate::code::Lower;
use crate::expr::scalar;

impl Lower<'_> {
    /// Ends the block in a branch on `e`, `==` or `!=` of records, vectors
    /// or arrays ([`composite_equality`]), to `t` or `f`.
    pub(crate) fn composite_branch(
        &mut self,
        e: &ast::Expr,
        t: BlockId,
        f: BlockId,
    ) -> Result<(), LowerError> {
        let o = &e.origin;
        let Some((eq, lhs, rhs)) = composite_equality(e) else {
            return Err(LowerError::Internal("no record compare".into()));
        };
        // Leaf by leaf would compare two references' generations, where
        // the interpreter compares what each reads (refs.rs).
        if self.m.refs == crate::refs::RefForm::Checked && crate::ends::holds_ref(self.m.p, &lhs.ty)
        {
            return Err(self.unsupported(
                "`==` or `!=` of records holding a reference to an actor where an actor can end (patterns.md Errata 61)",
                o,
            ));
        }
        // C14 a leaf at a time (patterns.md Errata 11, 40): the
        // first unequal leaf decides.
        let (same, differ) = if eq { (t, f) } else { (f, t) };
        let a = self.parts(lhs)?;
        let b = self.parts(rhs)?;
        if a.len() != b.len() {
            return Err(LowerError::Internal(
                "records of two shapes compared".into(),
            ));
        }
        let n = a.len();
        for (i, (x, y)) in a.into_iter().zip(b).enumerate() {
            let next = if i + 1 == n { same } else { self.new_block(o) };
            let cond = Cond::Compare {
                op: Compare::Eq,
                a: x,
                b: y,
            };
            self.finish(
                o,
                Term::If {
                    cond,
                    then: next,
                    otherwise: differ,
                },
            );
            if next != same {
                self.enter(next);
            }
        }
        if n == 0 {
            self.finish(o, Term::Goto(same));
        }
        Ok(())
    }

    /// `dst` = 1 or 0 by a branch on `e`.
    pub(crate) fn bool_by_branch(&mut self, e: &ast::Expr, dst: Operand) -> Result<(), LowerError> {
        let o = &e.origin;
        let (t, f, join) = (self.new_block(o), self.new_block(o), self.new_block(o));
        self.branch(e, t, f)?;
        for (b, v) in [(t, 1), (f, 0)] {
            self.enter(b);
            let src = Operand::Imm {
                value: v,
                ty: Scalar::Bool,
            };
            self.op(
                o,
                Op::Copy {
                    dst: dst.clone(),
                    src,
                },
            );
            self.finish(o, Term::Goto(join));
        }
        self.enter(join);
        Ok(())
    }

    /// Whether name `n` is the `for` item (or `any`'s or `all`'s `it`).
    pub(crate) fn is_item(&self, n: &Name) -> bool {
        match (n, self.item) {
            (Name::Local(s), Some((i, _))) => s.0 == i,
            (Name::Builtin(ast::BuiltinValue::It), Some(_)) => true,
            _ => false,
        }
    }

    /// Whether `n` is `self` in a script or handler, whose reference is
    /// the owner's own slot: the base, or inside a `for` the saved base
    /// (values.rs ▸ actor_at), since there the base is the item. A proc
    /// or `fn` has no `self`.
    pub(crate) fn is_self(&self, n: &Name) -> bool {
        matches!(n, Name::SelfActor) && self.routine.is_none()
    }

    /// Whether `e` is the `for` item or `self` as a reference, or made an
    /// optional one: a value that is an actor's slot address, its slot's
    /// first byte (see [`Lower::own_slot`]).
    pub(crate) fn base_ref(&self, e: &ast::Expr) -> bool {
        match &e.kind {
            ExprKind::Name(n) => self.is_item(n) || self.is_self(n),
            ExprKind::Convert { value, .. } => {
                scalar(&e.ty) == Some(Scalar::U16)
                    && scalar(&value.ty) == Some(Scalar::U16)
                    && self.base_ref(value)
            }
            _ => false,
        }
    }

    /// Whether `e` is [`Lower::base_ref`] and `self`.
    pub(crate) fn self_ref(&self, e: &ast::Expr) -> bool {
        let mut e = e;
        while let ExprKind::Convert { value, .. } = &e.kind {
            e = value;
        }
        self.base_ref(e) && matches!(e.kind, ExprKind::Name(Name::SelfActor))
    }

    /// The slot the base reference `e` ([`Lower::base_ref`]) names, as the
    /// operand at its first byte and the operand at its generation byte:
    /// the base for a `for` item (its generation as its iteration began
    /// where the body can replace it, recycle_refs.rs) and for `self`
    /// outside a `for`; the saved base for `self` inside one.
    pub(crate) fn own_slot(&self, e: &ast::Expr) -> (Operand, Operand) {
        let mut e = e;
        while let ExprKind::Convert { value, .. } = &e.kind {
            e = value;
        }
        let at = |offset: u16| {
            if matches!(&e.kind, ExprKind::Name(Name::SelfActor)) && self.item.is_some() {
                Operand::Saved {
                    offset,
                    ty: Scalar::U8,
                }
            } else {
                Operand::Base {
                    offset,
                    ty: Scalar::U8,
                }
            }
        };
        let generation = match (&e.kind, &self.item_gen) {
            (ExprKind::Name(Name::SelfActor), _) | (_, None) => at(crate::refs::SLOT_GEN),
            (_, Some(g)) => g.clone(),
        };
        (at(0), generation)
    }
}

/// `a == b` or `a != b` of records, vectors or arrays, a leaf at a time:
/// whether it is `==`, and its sides.
pub(crate) fn composite_equality(e: &ast::Expr) -> Option<(bool, &ast::Expr, &ast::Expr)> {
    match &e.kind {
        ExprKind::Binary {
            op: BinaryOp::Arith(op @ (BinOp::Eq | BinOp::Ne)),
            lhs,
            rhs,
            ..
        } if crate::composite::is_composite(&lhs.ty) || crate::composite::is_array(&lhs.ty) => {
            Some((*op == BinOp::Eq, lhs, rhs))
        }
        _ => None,
    }
}
