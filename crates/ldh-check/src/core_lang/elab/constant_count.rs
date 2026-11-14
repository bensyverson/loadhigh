//! A constant count (04 §6 ▸ Shifts, Revision 77; a manifest's `edition`,
//! 12 Revisions 49 and 980): a literal, a fold of literals, a typed
//! top-level `let` const_values.rs folds, or an integer operation on such
//! constants, a shift among them.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Operands, Type};

use super::Elab;

impl Elab<'_, '_> {
    /// The value of `e` where it is a constant count: a constant (a fold
    /// of literals), a typed top-level `let` const_values.rs folds, or an
    /// integer operation on such constants whose value its type holds
    /// (`SH + 1`; 04 §6 ▸ Shifts, Revision 77: "literals the checker
    /// folds", as const_values.rs folds them).
    pub(super) fn constant_value(&self, e: &Typed) -> Option<i64> {
        match &e.kind {
            TKind::Const(v) if matches!(e.ty, Type::Scalar(s) if s.integer()) => Some(v.raw()),
            TKind::Name(ldh_ir::ast::Name::Global(g)) => self.decls.constant(*g),
            TKind::Convert { value, .. } if matches!(e.ty, Type::Scalar(s) if s.integer()) => {
                self.constant_value(value)
            }
            // A shift's operands are its own shape, the result the value's
            // type (`(N + 1) << 1`).
            TKind::Binary {
                op,
                operands: Operands::Scalar(s) | Operands::Shift { value: s, .. },
                lhs,
                rhs,
            } if s.integer() => {
                let (a, b) = (self.constant_value(lhs)?, self.constant_value(rhs)?);
                let v = fold_int(*op, a, b)?;
                (s.lo()..=s.hi()).contains(&v).then_some(v)
            }
            _ => None,
        }
    }
}

/// `a op b` on integers, exactly; None for an operator that is no integer
/// operation, or a result past 64 bits, a division by zero or a shift
/// out of range.
fn fold_int(op: ldh_ir::ast::BinaryOp, a: i64, b: i64) -> Option<i64> {
    use ldh_ir::ast::BinaryOp as B;
    use ldh_tables::BinOp as T;
    match op {
        B::Arith(T::Add) => a.checked_add(b),
        B::Arith(T::Sub) => a.checked_sub(b),
        B::Arith(T::Mul) => a.checked_mul(b),
        B::Arith(T::Div) => a.checked_div(b),
        B::Arith(T::Rem) => a.checked_rem(b),
        B::Arith(T::BitAnd) => Some(a & b),
        B::Arith(T::BitOr) => Some(a | b),
        B::Arith(T::BitXor) => Some(a ^ b),
        B::Shl => u32::try_from(b).ok().and_then(|n| a.checked_shl(n)),
        B::Shr => u32::try_from(b).ok().and_then(|n| a.checked_shr(n)),
        _ => None,
    }
}
