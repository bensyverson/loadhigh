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

use ldh_diag::Code;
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

/// What a `none` operand is expected as: words with their own remedy, or
/// a type, whose remedy is check_mismatch's.
enum Expect {
    Words(&'static str, String, &'static str),
    Typed(Ty, String),
}

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH where a side of `b` is `none` (or an `if` of
    /// literals with `none` among its values) and nothing optional meets
    /// it; `l` and `r` are the sides' types. True when reported and `b`
    /// is to be typed Unknown. Out of line: `binary_level` is on the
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
        let op_text = b.op_token().map_or("", |t| t.text(b.0.source));
        match (is_none(le), is_none(re)) {
            (true, true) => {
                self.none_beside_none(op, op_text, le, re);
                true
            }
            (false, true) => self.one_none(op, op_text, (re, le, l), false),
            (true, false) => self.one_none(op, op_text, (le, re, r), true),
            (false, false) => {
                // Each `none` among an `if`'s literal values is reported,
                // and the rest of the pair judged as before (operand_ifs.rs
                // judges the other values), so this never stops `b`.
                self.none_values(op, op_text, (le, re, r));
                self.none_values(op, op_text, (re, le, l));
                false
            }
        }
    }

    /// `none` (`none`), the left side where `left`, beside `partner`, of
    /// type `ty`. True when reported.
    fn one_none(
        &mut self,
        op: BinOp,
        op_text: &str,
        (none, partner, ty): (Expr<'a>, Expr<'a>, &Ty),
        left: bool,
    ) -> bool {
        // An `if` of literals is a literal (rulings ▸ Fifty-ninth round 4).
        let literal_if = *ty == Ty::Unknown && self.literal_if(partner);
        let ty = if literal_if { &Ty::FixedLit } else { ty };
        match none_expect(op, op_text, partner, ty, left) {
            Some(want) => {
                self.report_none(none, want);
                true
            }
            None => false,
        }
    }

    /// `none op none`: once, at the right side of a comparison, which is
    /// expected as an optional, and at the left of any other operator; a
    /// `bool` operand of `&&` or `||` is expected at each side alone, as
    /// the elaborator types each.
    fn none_beside_none(&mut self, op: BinOp, op_text: &str, le: Expr<'a>, re: Expr<'a>) {
        if matches!(op, BinOp::And | BinOp::Or) {
            let place = format!("operand of {op_text}");
            self.report_none(le, Expect::Words("bool", place.clone(), NONE_IN_LOGIC));
            self.report_none(re, Expect::Words("bool", place, NONE_IN_LOGIC));
        } else if op.is_comparison() {
            let place = "a comparison with none".to_owned();
            self.report_none(re, Expect::Words("an optional", place, NONE_BESIDE_NONE));
        } else {
            let (want, remedy) = untyped_want(op);
            let place = format!("operand of {op_text}");
            self.report_none(le, Expect::Words(want, place, remedy));
        }
    }

    /// Each `none` among the values of `side` where it is an `if` whose
    /// values are all literals, expected as a plain `none` would be beside
    /// `partner`, of type `ty`: under every operator, a shift's and `&&`'s
    /// included, and beside another such `if`, which is a literal too
    /// (review rv64b F5: these five forms were accepted).
    fn none_values(
        &mut self,
        op: BinOp,
        op_text: &str,
        (side, partner, ty): (Expr<'a>, Expr<'a>, &Ty),
    ) {
        if !self.literal_if(side) {
            return;
        }
        // An `if` of literals is a literal (rulings ▸ Fifty-ninth round 4).
        let ty = if *ty == Ty::Unknown && self.literal_if(partner) {
            &Ty::FixedLit
        } else {
            ty
        };
        let arms = self.if_arms(side);
        // The side is left of the operator when the partner is right of it.
        let left = partner.syntax().range().0 > side.syntax().range().0;
        for (arm, _) in arms {
            let arm = unparen(arm);
            if is_none(arm)
                && let Some(want) = none_expect(op, op_text, partner, ty, left)
            {
                self.report_none(arm, want);
            }
        }
    }

    /// Whether `e` is an `if` whose values are all literals or `none`.
    pub(crate) fn literal_if(&self, e: Expr<'a>) -> bool {
        matches!(e, Expr::If(_)) && self.if_arms(e).iter().all(|(v, _)| literal_value(*v))
    }

    /// D-TYPE-MISMATCH at `none`, expected as `want`.
    fn report_none(&mut self, none: Expr<'a>, want: Expect) {
        match want {
            Expect::Typed(ty, place) => {
                self.check_mismatch(&ty, &Ty::Unknown, none, &place);
            }
            Expect::Words(want, place, remedy) => self.none_words(none, (want, &place), remedy),
        }
    }

    /// D-TYPE-MISMATCH at `none`, expected as `want` in `place`, with its
    /// own remedy, since no `as` makes `none` a value of any type.
    pub(crate) fn none_words(&mut self, none: Expr<'a>, (want, place): (&str, &str), remedy: &str) {
        let (start, end) = none.syntax().range();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", want),
                    ("place", place),
                    ("got", "none"),
                    ("expr", "none"),
                ],
            )
            .with_remedy(remedy);
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-TYPE-MISMATCH at each `none` kill target `e` may kill: `e`
    /// itself, a value of an `if`, a `??`'s default (review rv66b F3:
    /// `kill none` and `kill if t { c } else { none }` were clean). By a
    /// loop, not recursion.
    #[inline(never)]
    pub(crate) fn killed_nones(&mut self, e: Expr<'a>) {
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match unparen(e) {
                Expr::If(i) => {
                    todo.extend(i.else_value());
                    todo.extend(i.then_value());
                }
                Expr::Coalesce(c) => todo.extend(c.rhs()),
                e if is_none(e) => self.none_words(e, KILL_WANTS, NONE_KILLED),
                _ => {}
            }
        }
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

/// What `none`, the left side of `op` where `left`, is expected as beside
/// `partner`, of type `ty`; None where `none` is legal there or another
/// rule judges it: beside an optional, or a reference that is not one,
/// which is D-NEVER-NONE's (optional_conds.rs), or a side of no known type.
fn none_expect(op: BinOp, op_text: &str, partner: Expr<'_>, ty: &Ty, left: bool) -> Option<Expect> {
    // A shift's value is expected whatever its count is, and its count
    // where its value is one a shift takes (else the value is refused,
    // and the count is not reached, as in the elaborator); an operand of
    // `&&` or `||` alone.
    match op {
        BinOp::Shl | BinOp::Shr if left => {
            if *ty == Ty::Unknown {
                return None;
            }
            let place = format!("operand of {op_text}");
            return Some(Expect::Words("an integer", place, NONE_AS_INTEGER));
        }
        BinOp::Shl | BinOp::Shr => {
            let shifted = matches!(
                ty,
                Ty::Int(_) | Ty::IntLit(_) | Ty::Fx | Ty::Px | Ty::Index(..) | Ty::Row(..)
            );
            if !shifted {
                return None;
            }
            let place = format!("count of {op_text}");
            return Some(Expect::Words("an unsigned integer", place, NONE_AS_COUNT));
        }
        BinOp::And | BinOp::Or => {
            let place = format!("operand of {op_text}");
            return Some(Expect::Words("bool", place, NONE_IN_LOGIC));
        }
        _ => {}
    }
    if matches!(ty, Ty::Optional(_) | Ty::Unknown | Ty::Unit) || ty.is_actor_ref() {
        return None;
    }
    let place = if op.is_comparison() {
        format!("a comparison with {}", partner.syntax().text().trim())
    } else {
        format!("operand of {op_text}")
    };
    // A literal has no type of its own to expect `none` as (review rv63
    // F6: "expected 3 in operand of +").
    if matches!(ty, Ty::IntLit(_) | Ty::FixedLit) {
        let (want, remedy) = untyped_want(op);
        return Some(Expect::Words(want, place, remedy));
    }
    let want = match op {
        BinOp::Mul | BinOp::WrapMul | BinOp::Div if matches!(ty, Ty::V2 | Ty::Vel2) => {
            if *ty == Ty::V2 { Ty::Px } else { Ty::Fx }
        }
        _ => ty.clone(),
    };
    Some(Expect::Typed(want, place))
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
