//! Binary operators by the row the typed AST gives each node (04 ▸ 6;
//! design part 12 ▸ The typed AST 4): the operands' one type, a vector
//! row, a shift, an exact comparison of two integer types, or equality of
//! a non-numeric type. The row is read, never re-derived from the values.

use ldh_ir::ast::{self, BinaryOp, ExprKind, Operands, Type, WrapOp as IrWrap};
use ldh_tables::one_type::{self, WrapOp};
use ldh_tables::{ArithError, BinOp, Value, shl, shr};

use crate::error::{DebugCheck, Fault, OverflowOp, R, Unsupported};
use crate::exec::Exec;
use crate::memory::World;
use crate::trail::Env;
use crate::value::{MISTYPED, Val};

fn wrap_op(w: IrWrap) -> WrapOp {
    match w {
        IrWrap::Add => WrapOp::Add,
        IrWrap::Sub => WrapOp::Sub,
        IrWrap::Mul => WrapOp::Mul,
    }
}

/// `x op y` in their one type (ldh-tables' one_type), an overflow the
/// debug check that names `op` and both operands.
fn checked(op: BinOp, x: Value, y: Value, at: &str) -> R<Value> {
    one_type::binop(op, x, y).map_err(|e| overflowed(op, x, y, e, at))
}

/// The fault for `e`, an error from `a op b`: an overflow is
/// [`DebugCheck::Overflow`] naming them, any other error is
/// [`Fault::arith`]'s.
#[inline(never)]
pub fn overflowed(op: BinOp, a: Value, b: Value, e: ArithError, at: &str) -> Fault {
    let op = match op {
        BinOp::Add => OverflowOp::Add,
        BinOp::Sub => OverflowOp::Sub,
        BinOp::Mul => OverflowOp::Mul,
        BinOp::Div => OverflowOp::Div,
        _ => return Fault::arith(e, at),
    };
    overflow_fault(op, a, b.raw(), e, at)
}

/// The fault for `e`, an error from `a op b` (`b` 0 for unary `-`).
pub fn overflow_fault(op: OverflowOp, a: Value, b: i64, e: ArithError, at: &str) -> Fault {
    match e {
        ArithError::Overflow { wrapped } => DebugCheck::Overflow {
            op,
            ty: a.ty(),
            a: a.raw(),
            b,
            wrapped: wrapped.raw(),
        }
        .into(),
        e => Fault::arith(e, at),
    }
}

/// The operator on two numbers of one row, by which operator it is.
fn scalar_op(op: BinaryOp, x: Value, y: Value, at: &str) -> R<Value> {
    let arith = |e| Fault::arith(e, at);
    match op {
        BinaryOp::Arith(b) => checked(b, x, y, at),
        BinaryOp::Wrap(w) => one_type::wrapping(wrap_op(w), x, y).map_err(arith),
        BinaryOp::Sat(s) => one_type::saturating(s, x, y).map_err(arith),
        _ => Err(Unsupported::new("this operator row", at).into()),
    }
}

/// `v << n` or `v >> n` in the value's type, the count never masked, and a
/// count at or past the width giving 0, or the sign for `>>` (04 ▸ 6,
/// shifts; rulings ▸ Fiftieth round 9).
pub fn shift(left: bool, x: Value, count: i64, at: &str) -> R<Value> {
    let n = u32::try_from(count).map_err(|_| Unsupported::new("a negative shift count", at))?;
    Ok(if left { shl(x, n) } else { shr(x, n) })
}

impl<'a> Exec<'_, 'a> {
    /// `a op b`. Only the left operand is evaluated here, since a
    /// right-nested chain stacks this frame once per level (`binary_rest`).
    pub(crate) fn binary(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        let ExprKind::Binary { lhs, .. } = &e.kind else {
            unreachable!("value sends only binary nodes")
        };
        if let ExprKind::Binary { .. } = lhs.kind {
            return self.left_chain(e, env, base);
        }
        let l = self.value(lhs, env, base)?;
        self.binary_rest(e, l, env, base)
    }

    /// `a op b` and the operands it evaluated, each once: the left, and the
    /// right unless `&&` or `||` short-circuited. A failed `expect` shows
    /// these (harness.rs), never a side the condition skipped or a call
    /// run a second time (review rv72).
    pub(crate) fn binary_sides(
        &mut self,
        e: &'a ast::Expr,
        env: &mut Env,
        base: usize,
    ) -> R<(Val, Val, Option<Val>)> {
        let ExprKind::Binary { op, lhs, rhs, .. } = &e.kind else {
            unreachable!("binary_sides takes only binary nodes")
        };
        let l = self.value(lhs, env, base)?;
        if let BinaryOp::And | BinaryOp::Or = op {
            let at = self.text(&e.origin);
            let lt = l.truth(at)?;
            if lt == (*op == BinaryOp::Or) {
                return Ok((Val::Num(Value::bool(lt)), l, None));
            }
            let r = self.rhs(rhs, env, base)?;
            let rt = r.truth(at)?;
            return Ok((Val::Num(Value::bool(rt)), l, Some(r)));
        }
        let r = self.rhs(rhs, env, base)?;
        let out = self.operate(e, l.clone(), r.clone())?;
        Ok((out, l, Some(r)))
    }

    /// A left-nested chain (`a + b - c`, any operators), folded in a loop,
    /// leftmost operand first, so that the checker's longest sum stacks one
    /// level rather than one per term (review rv25 F1: its depth left
    /// nothing for the `emit`s around it).
    fn left_chain(&mut self, e: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        let mut spine = vec![e];
        let mut lhs = e;
        while let ExprKind::Binary { lhs: inner, .. } = &lhs.kind {
            lhs = inner;
            if let ExprKind::Binary { .. } = lhs.kind {
                spine.push(lhs);
            }
        }
        let mut l = self.value(lhs, env, base)?;
        while let Some(b) = spine.pop() {
            l = self.binary_rest(b, l, env, base)?;
        }
        Ok(l)
    }

    fn binary_rest(&mut self, e: &'a ast::Expr, l: Val, env: &mut Env, base: usize) -> R<Val> {
        let ExprKind::Binary { op, rhs, .. } = &e.kind else {
            unreachable!("binary_rest takes only binary nodes")
        };
        // `&&` and `||` short-circuit, left to right (04 ▸ 6).
        if let BinaryOp::And | BinaryOp::Or = op {
            let at = self.text(&e.origin);
            let lt = l.truth(at)?;
            if lt == (*op == BinaryOp::Or) {
                return Ok(Val::Num(Value::bool(lt)));
            }
            let r = self.rhs(rhs, env, base)?.truth(at)?;
            return Ok(Val::Num(Value::bool(r)));
        }
        let r = self.rhs(rhs, env, base)?;
        self.operate(e, l, r)
    }

    /// A binary operator's right operand, weighed for the frames a
    /// right-nested chain stacks (depth.rs).
    fn rhs(&mut self, rhs: &'a ast::Expr, env: &mut Env, base: usize) -> R<Val> {
        self.deeper(crate::depth::RHS_WEIGHT, self.text(&rhs.origin))?;
        let out = self.value(rhs, env, base);
        self.shallower(crate::depth::RHS_WEIGHT);
        out
    }

    /// `l op r`, the operands of `e`, once both are evaluated, by the row
    /// `e` holds. Out of `binary`'s frame, which a left-nested sum stacks
    /// once per term.
    #[inline(never)]
    fn operate(&self, e: &'a ast::Expr, l: Val, r: Val) -> R<Val> {
        let ExprKind::Binary {
            op,
            operands,
            lhs,
            rhs,
        } = &e.kind
        else {
            unreachable!("operate takes only binary nodes")
        };
        let at = self.text(&e.origin);
        let op = *op;
        if !matches!(operands, Operands::Equality(_)) {
            crate::chain::plain_operands(&lhs.ty, Some(&rhs.ty), at)?;
        }
        match (operands, l, r) {
            (Operands::Scalar(s), l, r) => {
                scalar_op(op, l.num(*s, at)?, r.num(*s, at)?, at).map(Val::Num)
            }
            (Operands::Compare { lhs: a, rhs: b }, l, r) => {
                scalar_op(op, l.num(*a, at)?, r.num(*b, at)?, at).map(Val::Num)
            }
            (Operands::Shift { value, count }, l, r) => {
                let left = op == BinaryOp::Shl;
                if !left && op != BinaryOp::Shr {
                    return Err(Unsupported::new(MISTYPED, at).into());
                }
                let n = r.num(*count, at)?.raw();
                shift(left, l.num(*value, at)?, n, at).map(Val::Num)
            }
            (Operands::Vector(_), Val::Vec2(ax, ay), Val::Vec2(bx, by)) => match op {
                BinaryOp::Arith(b @ (BinOp::Eq | BinOp::Ne)) => {
                    let same = ax == bx && ay == by;
                    Ok(Val::Num(Value::bool(same == (b == BinOp::Eq))))
                }
                _ => Ok(Val::Vec2(
                    scalar_op(op, ax, bx, at)?,
                    scalar_op(op, ay, by, at)?,
                )),
            },
            (Operands::VectorScalar(_, s), l, r) => {
                // The vector is the side whose type is one; `16 * d` keeps
                // its written order.
                if matches!(lhs.ty, Type::V2 | Type::Vel2) {
                    let (Val::Vec2(x, y), k) = (l, r.num(*s, at)?) else {
                        return Err(Unsupported::new(MISTYPED, at).into());
                    };
                    Ok(Val::Vec2(
                        scalar_op(op, x, k, at)?,
                        scalar_op(op, y, k, at)?,
                    ))
                } else {
                    let (k, Val::Vec2(x, y)) = (l.num(*s, at)?, r) else {
                        return Err(Unsupported::new(MISTYPED, at).into());
                    };
                    Ok(Val::Vec2(
                        scalar_op(op, k, x, at)?,
                        scalar_op(op, k, y, at)?,
                    ))
                }
            }
            (Operands::Equality(ty), l, r) => self.equality(op, ty, l, r, at),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }

    /// `l == r` or `l != r` on two values of type `ty`, non-numeric or
    /// optional: a reference compares as it reads now, so one to a freed
    /// or reused slot equals `none`; a tag or handle by its value; a
    /// chain's optional value is present and equal, or none on both sides
    /// (the optional-chaining design ▸ P8).
    fn equality(&self, op: BinaryOp, ty: &Type, l: Val, r: Val, at: &str) -> R<Val> {
        let eq = match op {
            BinaryOp::Arith(BinOp::Eq) => true,
            BinaryOp::Arith(BinOp::Ne) => false,
            _ => return Err(Unsupported::new(MISTYPED, at).into()),
        };
        let same = match (l, r) {
            (Val::Actor(x), Val::Actor(y)) => self.world.present(x)? == self.world.present(y)?,
            (Val::Num(x), Val::Num(y)) if x.ty() == y.ty() => x.raw() == y.raw(),
            (Val::Vec2(ax, ay), Val::Vec2(bx, by)) => ax == bx && ay == by,
            // A chain's none against a present value of its optional type.
            (
                Val::Actor(None),
                Val::Num(_) | Val::Vec2(..) | Val::Record(_) | Val::Array(_) | Val::Asset(_),
            )
            | (
                Val::Num(_) | Val::Vec2(..) | Val::Record(_) | Val::Array(_) | Val::Asset(_),
                Val::Actor(None),
            ) if matches!(ty, Type::Optional(_)) => false,
            // An asset handle by identity, whatever its tileset (rulings ▸
            // Sixty-eighth round 1).
            (Val::Asset(x), Val::Asset(y)) => x == y,
            // Two records of one type, field by field (03 ▸ Records), and
            // two arrays of one type, element by element (04 §6; rulings ▸
            // Eighty-eighth round 16).
            (x @ (Val::Record(_) | Val::Array(_)), y @ (Val::Record(_) | Val::Array(_))) => {
                stored_equal(self.world, &x, &y, at)?
            }
            (Val::Text(_), Val::Text(_)) => {
                return Err(Unsupported::new(TEXT_COMPARED, at).into());
            }
            _ => {
                return Err(Unsupported::new("this equality", at).into());
            }
        };
        Ok(Val::Num(Value::bool(same == eq)))
    }
}

/// Whether two stored values of one type are equal, as a record's fields
/// compare (03 ▸ Records): a number by its value, a vector by both
/// components, an array element by element, a record field by field, an
/// asset handle by identity, and an actor reference by identity as it
/// reads now, never followed, so a dead one equals none and any other dead
/// one, as `equality` compares one alone (rulings ▸ Eighty-seventh round
/// 6). A union's variant is never compared (D-UNION-EQUALITY), nor values
/// of two types: each stops the run, as the typed AST never holds them.
fn stored_equal(world: &World<'_>, a: &Val, b: &Val, at: &str) -> R<bool> {
    // A worklist of the pairs left, in the order a recursion would meet
    // them, so a value nested deep costs heap, not stack.
    let mut pairs = vec![(a, b)];
    let mut same = true;
    while let Some(pair) = pairs.pop() {
        same &= match pair {
            (Val::Num(x), Val::Num(y)) if x.ty() == y.ty() => x.raw() == y.raw(),
            (Val::Vec2(ax, ay), Val::Vec2(bx, by)) => ax == bx && ay == by,
            (Val::Actor(x), Val::Actor(y)) => world.present(*x)? == world.present(*y)?,
            (Val::Asset(x), Val::Asset(y)) => x == y,
            (Val::Array(xs), Val::Array(ys)) | (Val::Record(xs), Val::Record(ys)) => {
                if xs.len() != ys.len() {
                    return Err(Unsupported::new(MISTYPED, at).into());
                }
                pairs.extend(xs.iter().zip(ys).rev());
                true
            }
            (Val::Variant(..), Val::Variant(..)) => {
                return Err(Unsupported::new(UNION_COMPARED, at).into());
            }
            (Val::Text(_), Val::Text(_)) => {
                return Err(Unsupported::new(TEXT_COMPARED, at).into());
            }
            _ => return Err(Unsupported::new(MISTYPED, at).into()),
        };
    }
    Ok(same)
}

/// A union inside a record or array compared with `==` or `!=`.
const UNION_COMPARED: &str = "a union compared with == inside a record or an array, which the checker refuses (D-UNION-EQUALITY)";

/// Two texts compared with `==` or `!=`, alone or inside a record or an
/// array, which the checker refuses (rulings ▸ Ninety-second round 3), so
/// no checked program reaches it: an internal guard.
const TEXT_COMPARED: &str = "a text compared with ==, alone or inside a record or an array, which the checker refuses (D-TEXT-EQUALITY)";
