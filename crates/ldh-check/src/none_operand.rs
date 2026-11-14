//! `none` as a plain binary operand where no optional meets it (`n +
//! none`, `n == none`, `b && none`, `n << none`, `3 + none`, `none <<
//! n`, `none == none`): D-TYPE-MISMATCH at the `none`, worded as the
//! elaborator words each (part 12 ▸ Typing; leaf `U1MzwO`; review rv63 F4
//! to F7). 08 Revision 116 refused the compound form, `n += none`
//! (mismatch.rs ▸ compound_none). Beside a typed value `none` is expected
//! as that value's type (a scaled vector's component for `p * none`), as
//! a `bool` under `&&` or `||`, as an unsigned count on a shift's right
//! and an integer on its left; beside a literal, which has no type of its
//! own, as a number (an integer under a bitwise operator or `%`); beside
//! another `none` in a comparison, as an optional. An `if` of literals
//! standing as an operand has each `none` among its values judged so.

use ldh_syntax::ast::{BinExpr, BinOp, Expr, LitKind, UnOp};

use crate::check::Checker;
use crate::mismatch::is_none;
use crate::operand_ifs::unparen;
use crate::ty::Ty;

/// The remedy for `none` as an operand of `&&` or `||`, in both checkers:
/// 08's "convert it (as)" cannot be followed, since no `as` turns `none`
/// into a `bool`.
pub(crate) const NONE_IN_LOGIC: &str = "write a bool here; none is no bool";

/// The remedy for `none` as a shift's count (`n << none`, `n <<= none`),
/// in both checkers: no `as` turns `none` into a number either.
/// The remedy for `none` killed (`kill none`, or a `none` value of a
/// kill's `if` or `??`: review rv66b F3, F4).
pub(crate) const NONE_KILLED: &str = "kill an actor here; none is no actor";

/// What `kill none` expects, and where, as D-TYPE-MISMATCH names them.
pub(crate) const KILL_WANTS: (&str, &str) = ("an actor", "kill");

pub(crate) const NONE_AS_COUNT: &str = "write an unsigned integer here; none is no number";

/// The remedy for `none` where an integer is expected: a shift's value, or
/// an operand of a bitwise operator or `%` beside a literal or `none`.
pub(crate) const NONE_AS_INTEGER: &str = "write an integer here; none is no number";

/// The remedy for `none` beside a literal or `none` under arithmetic or a
/// comparison, where a number is expected.
pub(crate) const NONE_AS_NUMBER: &str = "write a number here; none is no number";

/// The remedy for `none` compared with `none`: only an optional is
/// compared with `none`, and two nones are always equal.
pub(crate) const NONE_BESIDE_NONE: &str =
    "compare an optional with none; two nones are always equal";

/// Whether `place` is an operand of `&&` or `||`, as both checkers word it.
pub(crate) fn logic_operand(place: &str) -> bool {
    matches!(place, "operand of &&" | "operand of ||")
}

/// Whether `place` is a shift's count (`count of <<`, `count of >>=`), as
/// both checkers word it.
pub(crate) fn shift_count(place: &str) -> bool {
    place.starts_with("count of <<") || place.starts_with("count of >>")
}

/// What `none` is expected as where neither a type nor an optional meets
/// it under `op`, with its remedy: an integer under a shift, a bitwise
/// operator or `%`, else a number.
pub(crate) fn untyped_want(op: BinOp) -> (&'static str, &'static str) {
    match op {
        BinOp::Shl | BinOp::Shr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Rem => {
            ("an integer", NONE_AS_INTEGER)
        }
        _ => ("a number", NONE_AS_NUMBER),
    }
}

impl<'a> Checker<'a, '_> {
    /// Whether a side of `b` is `none` where nothing optional meets it
    /// (the elaborator's D-TYPE-MISMATCH), so `b` is typed Unknown; `l` and
    /// `r` are the sides' types. An `if` of literals with `none` among its
    /// values never stops `b`. Out of line: `binary_level` is on the
    /// nested-call cycle, so its own frame is the stack's budget
    /// (project/gotchas.md).
    #[inline(never)]
    pub(crate) fn none_operand(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let (Some(op), Some(le), Some(re)) = (b.op(), b.lhs(), b.rhs()) else {
            return false;
        };
        if matches!(op, BinOp::Range | BinOp::RangeIncl) {
            return false;
        }
        let (le, re) = (unparen(le), unparen(re));
        match (is_none(le), is_none(re)) {
            (true, true) => true,
            (false, true) => self.one_none(op, (le, l), false),
            (true, false) => self.one_none(op, (re, r), true),
            (false, false) => false,
        }
    }

    /// Whether `none`, the left side where `left`, is refused beside
    /// `partner`, of type `ty`.
    fn one_none(&mut self, op: BinOp, (partner, ty): (Expr<'a>, &Ty), left: bool) -> bool {
        // An `if` of literals is a literal (rulings ▸ Fifty-ninth round 4).
        let literal_if = *ty == Ty::Unknown && self.literal_if(partner);
        let ty = if literal_if { &Ty::FixedLit } else { ty };
        none_expected(op, ty, left)
    }

    /// Whether `e` is an `if` whose values are all literals or `none`.
    pub(crate) fn literal_if(&self, e: Expr<'a>) -> bool {
        matches!(e, Expr::If(_)) && self.if_arms(e).iter().all(|(v, _)| literal_value(*v))
    }

    /// The `none`s `e` is or holds: `e` itself, or each `none` among the
    /// values of an `if` whose values are all literals, which stands as a
    /// literal (rulings ▸ Fifty-ninth round 4). Empty for any other `e`.
    pub(crate) fn literal_nones(&self, e: Expr<'a>) -> Vec<Expr<'a>> {
        let e = unparen(e);
        if is_none(e) {
            return vec![e];
        }
        if !self.literal_if(e) {
            return Vec::new();
        }
        self.if_arms(e)
            .into_iter()
            .map(|(v, _)| unparen(v))
            .filter(|v| is_none(*v))
            .collect()
    }
}

/// Whether `none` beside a partner of type `ty` under `op` (on the left
/// where `left`) is expected as a value it is not.
fn none_expected(op: BinOp, ty: &Ty, left: bool) -> bool {
    // A shift's value is expected whatever its count is, and its count
    // where its value is one a shift takes; an operand of `&&` or `||`
    // alone.
    match op {
        BinOp::Shl | BinOp::Shr if left => *ty != Ty::Unknown,
        BinOp::Shl | BinOp::Shr => matches!(
            ty,
            Ty::Int(_) | Ty::IntLit(_) | Ty::Fx | Ty::Px | Ty::Index(..) | Ty::Row(..)
        ),
        BinOp::And | BinOp::Or => true,
        _ => !(matches!(ty, Ty::Optional(_) | Ty::Unknown | Ty::Unit) || ty.is_actor_ref()),
    }
}

/// Whether `e` is a literal value of an `if` folded as a literal: a
/// number, negated or complemented, or `none`.
fn literal_value(e: Expr<'_>) -> bool {
    match unparen(e) {
        Expr::Literal(l) => matches!(l.kind(), LitKind::Int | LitKind::Fixed | LitKind::None),
        Expr::Unary(u) => {
            matches!(u.op(), Some(UnOp::Neg | UnOp::BitNot))
                && u.operand().is_some_and(|o| {
                    matches!(unparen(o), Expr::Literal(l) if matches!(l.kind(), LitKind::Int | LitKind::Fixed))
                })
        }
        _ => false,
    }
}
