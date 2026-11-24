//! A constant count (04 §6 ▸ Shifts, Revision 77; a manifest's `edition`,
//! 12 Revisions 49 and 980): a literal, a fold of literals, a typed
//! top-level `let` const_values.rs folds, or an integer operation on such
//! constants, a shift among them.

use ldh_ir::ast::{Check, Conversion, Expr as Typed, ExprKind as TKind, Operands, Type};

use super::Elab;

impl Elab<'_, '_> {
    /// The value of `e` where it is a constant count: a constant (a fold
    /// of literals), a typed top-level `let` const_values.rs folds, or an
    /// integer operation on such constants whose value its type holds
    /// (`SH + 1`; 04 §6 ▸ Shifts, Revision 77: "literals the checker
    /// folds", as const_values.rs folds them).
    pub(super) fn constant_value(&self, e: &Typed) -> Option<i64> {
        self.value_of(e, Fold::InRange)
    }

    /// The value of `e` as the target computes it, each integer operation
    /// wrapped in the type it computes in (04 §6: arithmetic wraps on the
    /// ROM), as const_values.rs ▸ fold folded the walk's counts: `T + 1`
    /// with `T: u8 = 255` is 0, and `H * 2 / 2 - 128` with `H: u8 = 128`
    /// is 128 (review rv83b F1). None where `e` is no constant count.
    pub(super) fn wrapped_value(&self, e: &Typed) -> Option<i64> {
        self.value_of(e, Fold::Wrapping)
    }

    fn value_of(&self, e: &Typed, fold: Fold) -> Option<i64> {
        match &e.kind {
            TKind::Const(v) if matches!(e.ty, Type::Scalar(s) if s.integer()) => Some(v.raw()),
            TKind::Name(ldh_ir::ast::Name::Global(g)) => self.decls.constant(*g),
            // An `as!` takes the low bits on the target (03 ▸ Conversions),
            // whatever the fold: `-1 as! u8` is 255 (review rv84a F1, F2).
            // Any other conversion keeps the value, which the target must
            // hold.
            TKind::Convert { conversion, value } => {
                let Type::Scalar(s) = e.ty else { return None };
                if !s.integer() {
                    return None;
                }
                let v = self.value_of(value, fold)?;
                match conversion {
                    Conversion::Cast {
                        check: Check::Unchecked,
                        ..
                    } => Some(wrap(v, s.lo(), s.hi())),
                    _ => (s.lo()..=s.hi()).contains(&v).then_some(v),
                }
            }
            // A shift's operands are its own shape, the result the value's
            // type (`(N + 1) << 1`).
            TKind::Binary {
                op,
                operands: Operands::Scalar(s) | Operands::Shift { value: s, .. },
                lhs,
                rhs,
            } if s.integer() => {
                let (a, b) = (self.value_of(lhs, fold)?, self.value_of(rhs, fold)?);
                // A wrapping operator wraps whatever the fold: its value is
                // in the type by definition (04 §6, Revision 1636).
                if let ldh_ir::ast::BinaryOp::Wrap(w) = op {
                    return Some(fold_wrapping(*w, a, b, s.lo(), s.hi()));
                }
                let v = fold_int(*op, a, b)?;
                match fold {
                    Fold::InRange => (s.lo()..=s.hi()).contains(&v).then_some(v),
                    Fold::Wrapping => Some(wrap(v, s.lo(), s.hi())),
                }
            }
            _ => None,
        }
    }
}

/// How [`Elab::value_of`] treats an operation's result past its type.
#[derive(Clone, Copy)]
enum Fold {
    /// No value: the type does not hold it.
    InRange,
    /// Wrapped into the type, as the target computes it.
    Wrapping,
}

/// `v` wrapped into `lo..=hi`.
fn wrap(v: i64, lo: i64, hi: i64) -> i64 {
    wrap_exact(i128::from(v), lo, hi)
}

fn wrap_exact(v: i128, lo: i64, hi: i64) -> i64 {
    let span = i128::from(hi) - i128::from(lo) + 1;
    let off = (v - i128::from(lo)).rem_euclid(span);
    i64::try_from(off + i128::from(lo)).expect("within lo..=hi")
}

/// `a +% b`, `a -% b` or `a *% b` in the type `lo..=hi` that holds both
/// operands: the exact result wrapped into it, however wide the type.
fn fold_wrapping(op: ldh_ir::ast::WrapOp, a: i64, b: i64, lo: i64, hi: i64) -> i64 {
    use ldh_ir::ast::WrapOp as W;
    let (a, b) = (i128::from(a), i128::from(b));
    let exact = match op {
        W::Add => a + b,
        W::Sub => a - b,
        W::Mul => a * b,
    };
    wrap_exact(exact, lo, hi)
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
