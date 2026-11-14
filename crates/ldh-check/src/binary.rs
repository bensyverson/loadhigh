//! Arithmetic rules: the common type of `l op r` (03 ▸ Arithmetic),
//! D-MIXED-WIDTH, D-NEGATE-UNSIGNED, and bitwise operators on integers only
//! (04 §6).

use ldh_syntax::ast::{BinExpr, BinOp, Expr, Node};

use crate::check::Checker;
use crate::operand_ifs::judged_by_value;
use crate::ty::{Arith, IntTy, Ty, arith};

impl<'a> Checker<'a, '_> {
    /// Types a binary expression. A left-nested chain (`a + b + c`, as
    /// deep as the parser allows) is typed bottom-up in a loop rather than
    /// by recursion, so its depth costs no stack.
    pub fn binary(&mut self, b: BinExpr<'a>) -> Ty {
        let mut spine = vec![b];
        while let Some(Expr::Binary(inner)) = spine.last().and_then(|s| s.lhs()) {
            spine.push(inner);
        }
        let innermost = *spine.last().expect("one level");
        // `.calm == m && k`: a variant on the left of the innermost
        // comparison takes the other side's type, so that side is typed
        // first (rulings ▸ Twenty-fifth round 1); the comparison is a bool.
        // `.calm == m` and `(4, -8) + pos`: the left side takes the right
        // side's type, so that innermost level is typed whole first.
        let mut l = Ty::Unknown;
        let left_done = self.innermost_left_typed(innermost, &mut l);
        if !left_done {
            l = innermost.lhs().map_or(Ty::Unknown, |e| self.expr(e));
        }
        let levels = spine.len() - usize::from(left_done);
        let base = self.guarded.len();
        for (i, level) in spine.iter().enumerate().take(levels).rev() {
            self.chain_guards(*level, base);
            l = self.binary_level(*level, l);
            if i > 0 {
                let key = self.key(level.0);
                self.out.expr_types.insert(key, l.clone());
            }
        }
        self.guarded.truncate(base);
        l
    }

    /// `K.alive && …`: the right side of an `&&` level runs only where its
    /// left side holds, so the single kinds whose `alive` the left side
    /// tests are guarded there (members.rs ▸ collect_guards). Along a chain
    /// `a && b && c` each level keeps what the one below it collected and
    /// adds the conjunct it brings, so a chain of n operands walks each
    /// once, not its whole prefix at every level (review rv26 F8); any
    /// other level drops what the chain collected, back to `base`.
    #[inline(never)]
    fn chain_guards(&mut self, level: BinExpr<'a>, base: usize) {
        if level.op() != Some(BinOp::And) {
            self.guarded.truncate(base);
            return;
        }
        match level.lhs() {
            Some(Expr::Binary(below)) if below.op() == Some(BinOp::And) => {
                if let Some(r) = below.rhs() {
                    self.collect_guards(r);
                }
            }
            lhs => {
                self.guarded.truncate(base);
                if let Some(l) = lhs {
                    self.collect_guards(l);
                }
            }
        }
    }

    /// Types `b`, the innermost level of a chain, into `l` when its left
    /// side takes its type from the right: a variant compared
    /// ([`Self::left_variant_compared`]), or a tuple operand of arithmetic,
    /// which takes a `v2` or `vel2` right operand's type (rulings ▸
    /// Forty-eighth round 2, question 215). False, typing nothing, for any
    /// other `b`. Out of line, so `binary`'s frame stays small
    /// (tests/depth.rs).
    #[inline(never)]
    fn innermost_left_typed(&mut self, b: BinExpr<'a>, l: &mut Ty) -> bool {
        if self.left_variant_compared(b) {
            *l = Ty::Bool;
            return true;
        }
        // A saturating operator types its tuple as `+` does (04 Revision
        // 88; review rv38 F2: `(2, 2) +| v` recorded no type).
        let op = b.op().and_then(|o| match o {
            BinOp::SatAdd | BinOp::SatSub => Some(Arith::Saturating),
            o => arith_of(o),
        });
        let (Some(lhs), Some(rhs), Some(op)) = (b.lhs(), b.rhs(), op) else {
            return false;
        };
        if !crate::tuples::is_tuple(lhs) {
            return false;
        }
        let r = self.expr(rhs);
        let left = if matches!(r, Ty::V2 | Ty::Vel2) {
            self.tuple_operand(lhs, &r)
        } else {
            self.expr(lhs)
        };
        *l = self.common_type(b, &left, &r, op);
        let key = self.key(b.0);
        self.out.expr_types.insert(key, l.clone());
        true
    }

    /// Types comparison `b` when a variant stands on its left (`.calm ==
    /// m`, `(.Idle) == a`, `Act.Idle == a`), recording its type where it is
    /// not the whole chain; false, typing nothing, for any other `b`.
    #[inline(never)]
    fn left_variant_compared(&mut self, b: BinExpr<'a>) -> bool {
        let comparing = b.op().is_some_and(|o| matches!(o, BinOp::Eq | BinOp::Ne));
        let (Some(lhs), Some(rhs)) = (b.lhs(), b.rhs()) else {
            return false;
        };
        if !comparing || !self.is_variant(lhs) {
            return false;
        }
        self.member_compared(b, lhs, rhs);
        let key = self.key(b.0);
        self.out.expr_types.insert(key, Ty::Bool);
        true
    }

    /// One level of a binary chain, its left side typed `l`.
    fn binary_level(&mut self, b: BinExpr<'a>, mut l: Ty) -> Ty {
        // `m == .calm`: the member is typed against the left side.
        let comparing = b.op().is_some_and(|o| matches!(o, BinOp::Eq | BinOp::Ne));
        let mut r = match b.rhs() {
            Some(e) if comparing => self.compared(b, e, &l),
            Some(e) if crate::tuples::tuple_beside(&l, e) => self.tuple_operand(e, &l),
            Some(e) => self.expr(e),
            None => Ty::Unknown,
        };
        self.complement_partners(b, &mut l, &mut r);
        if self.none_operand(b, &l, &r) {
            return Ty::Unknown;
        }
        let Some(op) = b.op() else {
            return Ty::Unknown;
        };
        let arith_op = match op {
            BinOp::Add | BinOp::WrapAdd => Arith::Add,
            BinOp::Sub | BinOp::WrapSub => Arith::Sub,
            BinOp::Mul | BinOp::WrapMul => Arith::Mul,
            BinOp::Div => Arith::Div,
            BinOp::Rem => Arith::Rem,
            BinOp::BitAnd => Arith::BitAnd,
            BinOp::BitOr => Arith::BitOr,
            BinOp::BitXor => Arith::BitXor,
            BinOp::SatAdd | BinOp::SatSub => Arith::Saturating,
            BinOp::Shl | BinOp::Shr => return self.checked_shift(b, op == BinOp::Shl, &l, &r),
            BinOp::Range | BinOp::RangeIncl => return Ty::Unknown,
            _ => {
                // Comparisons and logic; mixing widths is checked in the
                // common type all the same.
                if op.is_comparison() {
                    self.compared_operands(b, &l, &r);
                } else {
                    self.optional_operand(b, &l, &r);
                }
                return Ty::Bool;
            }
        };
        if is_bitwise(op) || op == BinOp::Rem {
            let operands = [
                (b.lhs().map(|e| e.syntax()), &l),
                (b.rhs().map(|e| e.syntax()), &r),
            ];
            if !self.integer_operands(op, operands) {
                return Ty::Unknown;
            }
        }
        self.common_type(b, &l, &r, arith_op)
    }

    /// Whether both operands of `op` (spelled `op_text`, or its compound
    /// form `&=`) are of a type it takes: a bitwise operator takes bits, and
    /// `%` no fixed point, which 04 ▸ 6 gives no remainder. If not,
    /// D-TYPE-MISMATCH on the first that is not, so two wrong operands
    /// report once.
    pub fn integer_operands(&mut self, op: BinOp, operands: [(Option<Node<'a>>, &Ty); 2]) -> bool {
        if self.optional_operand_nodes(&operands) {
            return false;
        }
        let takes = |t: &Ty| {
            if op == BinOp::Rem {
                !is_fixed(t)
            } else {
                takes_bits(t)
            }
        };
        operands.into_iter().all(|(_, t)| takes(t))
    }

    /// The operands of comparison `b`, typed `l` and `r`: D-MIXED-WIDTH as
    /// for arithmetic, and D-TYPE-MISMATCH at the right side for tile kinds
    /// of two tilesets or rows of two tables, naming both (03 ▸ Asset
    /// handles; review rv18 F2; rulings ▸ Forty-eighth round 21).
    /// Out of line, so `binary_level`'s frame stays small (tests/depth.rs).
    #[inline(never)]
    fn compared_operands(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) {
        if self.optional_operand(b, l, r) {
            return;
        }
        // `b?.hp == 3`: present and equal (the optional-chaining design ▸
        // P8), so each side is held to the other as its value.
        let (l, r) = (
            crate::optional_chain::present(l),
            crate::optional_chain::present(r),
        );
        self.common_type(b, l, r, Arith::Compare);
    }

    /// The common type of `l op r`; Unknown where the operands meet in
    /// none (the elaborator's refusal: `operands`).
    fn common_type(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> Ty {
        if self.optional_operand(b, l, r)
            || self.scalar_before_vector(b, l, r, op)
            || self.binary_no_row(b, l, r, op)
        {
            return Ty::Unknown;
        }
        if (judged_by_value(l) || judged_by_value(r))
            && let Some(t) = self.operand_arms(b, l, r, op)
        {
            return t;
        }
        if op != Arith::Compare && self.fixed_literal_operands(b, l, r, op) {
            return Ty::Unknown;
        }
        arith(op, l, r).unwrap_or(Ty::Unknown)
    }

    /// D-TYPE-MISMATCH where `b`'s operator has no row for `l` with `r`
    /// (operator_rows.rs). Out of line, so `mixed`'s frame stays small.
    #[inline(never)]
    fn binary_no_row(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> bool {
        let ordering = b
            .op()
            .is_some_and(|o| matches!(o, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge));
        self.no_row(
            op,
            ordering,
            [
                (b.lhs().map(|e| e.syntax()), l),
                (b.rhs().map(|e| e.syntax()), r),
            ],
        )
    }
}

/// D-LITERAL-RANGE's remedy for integer literal `value`, which integer
/// type `ty` does not hold: the smallest integer type holding both, never
/// the catalog's `px` (review rv34 F7), or a value `ty` holds where no
/// 32-bit type holds both.
pub(crate) fn int_range_remedy(value: i64, ty: IntTy) -> String {
    match crate::literal_locals::int_holding(value.min(ty.min()), value.max(ty.max())) {
        Some(t) => format!("use {t}, or a smaller value"),
        None => format!("write a value {ty} holds"),
    }
}

/// The arithmetic operator `op` is, if it is one whose result type 04 §6
/// defines by the common type (not a shift, a range, a comparison or a
/// saturating operator). A wrap, `+%`, is typed as its plain operator
/// until the hard line's typing (rulings ▸ Fifty-second round 1).
pub(crate) fn arith_of(op: BinOp) -> Option<Arith> {
    Some(match op {
        BinOp::Add | BinOp::WrapAdd => Arith::Add,
        BinOp::Sub | BinOp::WrapSub => Arith::Sub,
        BinOp::Mul | BinOp::WrapMul => Arith::Mul,
        BinOp::Div => Arith::Div,
        BinOp::Rem => Arith::Rem,
        BinOp::BitAnd => Arith::BitAnd,
        BinOp::BitOr => Arith::BitOr,
        BinOp::BitXor => Arith::BitXor,
        _ => return None,
    })
}

/// Whether `op` is a bitwise operator, `&`, `|` or `^`, whose operands
/// must be integers (04 ▸ 6).
pub fn is_bitwise(op: BinOp) -> bool {
    matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
}

/// A fixed-point operand, typed or a literal.
fn is_fixed(t: &Ty) -> bool {
    matches!(t, Ty::Fx | Ty::Px | Ty::FixedLit)
}

/// Whether a bitwise operator takes an operand of type `t`: an integer, or
/// a type not known here (reported elsewhere, if at all).
pub fn takes_bits(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Int(_) | Ty::IntLit(_) | Ty::Index(..) | Ty::Row(..) | Ty::Unknown
    )
}
