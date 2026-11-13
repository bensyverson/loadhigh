//! Operations on constants that are refused at compile time (rulings ▸
//! Fiftieth round 8 and 9, question 343): a division or a remainder by a
//! constant zero (D-DIVIDE-BY-ZERO: the interpreter would stop there and
//! the ROM's routine give all ones, and it is never meant); a constant
//! shift count at or past the left operand's width, `fx` 16 and `px` 24
//! raw bits among them, or negative (D-LITERAL-RANGE: a shift is strict,
//! so such a count leaves no bits, or only the sign); and a left shift of
//! two literals whose exact value is past 64 bits (D-LITERAL-RANGE, as
//! other literal arithmetic is). Each in an operator and in its compound
//! assignment (`x /= 0`, `x <<= 9`). A constant is a literal, literals the
//! checker folds, or a top-level `let` it folds (const_values.rs). A count
//! that is no constant is any unsigned integer (04 §6 ▸ Shifts): one of a
//! signed type is D-TYPE-MISMATCH, as a wait's is (wait_counts.rs).

use ldh_diag::Code;
use ldh_syntax::ast::{AssignStmt, BinExpr, BinOp, Expr, Node};
use ldh_tables::Scalar;

use crate::check::Checker;
use crate::literal_scan::{Lit, literal};
use crate::ty::{IntTy, Ty, shift};

/// The width a shift's left operand has: its type's name, its raw bits,
/// and whether a `>>` keeps its sign.
struct Width {
    name: String,
    bits: u32,
    signed: bool,
}

impl Width {
    /// The width of a left operand of type `t`, where it has one.
    fn of(t: &Ty) -> Option<Width> {
        let scalar = |s: Scalar| Width {
            name: s.name().to_owned(),
            bits: s.bits(),
            signed: s.signed(),
        };
        match t.numeric() {
            Ty::Int(it) => Some(Width {
                name: it.to_string(),
                bits: u32::from(it.bits),
                signed: it.signed,
            }),
            Ty::Fx => Some(scalar(Scalar::Fx)),
            Ty::Px => Some(scalar(Scalar::Px)),
            _ => None,
        }
    }

    /// The article the name takes read aloud: `an i8`, `an fx`, `a u8`.
    fn article(&self) -> &'static str {
        if self.name.starts_with(['i', 'f']) {
            "an"
        } else {
            "a"
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// Whether `e`, typed `t`, is a constant zero: an integer constant that
    /// folds to 0, or the literal `0.0`.
    fn is_zero(&self, e: Expr<'a>, t: &Ty) -> bool {
        match t.numeric() {
            Ty::IntLit(v) => *v == 0,
            // A literal `0.0`, or an untyped `let` of one (const_values.rs).
            Ty::FixedLit => {
                matches!(literal(e, false), Some(Lit::Fixed(0, _)))
                    || self.const_value(e) == Some(0)
            }
            _ => self.const_value(e) == Some(0),
        }
    }

    /// D-DIVIDE-BY-ZERO at `at`, a division or remainder whose divisor `e`
    /// (typed `t`) is a constant zero.
    #[inline(never)]
    pub(crate) fn divides_by_zero(&mut self, at: Node<'a>, e: Option<Expr<'a>>, t: &Ty) {
        if !crate::shadow::ON && e.is_some_and(|e| self.is_zero(e, t)) {
            self.report_at(Code::DivideByZero, at, &[("expr", at.text().trim())]);
        }
    }

    /// The type of shift `b`, `l << r` (`left`) or `l >> r`, after its
    /// constant checks; Unknown where a literal is shifted by a count that
    /// is no constant (literal_shift.rs).
    #[inline(never)]
    pub(crate) fn checked_shift(&mut self, b: BinExpr<'a>, left: bool, l: &Ty, r: &Ty) -> Ty {
        if self.optional_operand(b, l, r) {
            return Ty::Unknown;
        }
        let op = b.op_token().map_or("", |t| t.text(b.0.source));
        if self.shift_operands_refused((b.lhs(), l), (b.rhs(), r), op) {
            return Ty::Unknown;
        }
        let refused = self.literal_shifted(b, l, r);
        // A literal shifted by a count the checker folds is literals alone,
        // and so is an untyped top-level `let` of literals (question 380).
        let (folded_l, folded_r);
        let l = match (l.numeric(), b.lhs()) {
            (Ty::Unknown, Some(e)) if !refused => match self.const_value(e) {
                Some(v) => {
                    folded_l = Ty::IntLit(v);
                    &folded_l
                }
                None => l,
            },
            _ => l,
        };
        let r = match (l.numeric(), r.numeric(), b.rhs()) {
            (Ty::IntLit(_), Ty::Int(_), Some(count)) => match self.const_value(count) {
                Some(n) => {
                    folded_r = Ty::IntLit(n);
                    &folded_r
                }
                None => r,
            },
            _ => r,
        };
        let t = if refused {
            Ty::Unknown
        } else {
            shift(left, l, r)
        };
        if let (Ty::IntLit(x), Ty::IntLit(n)) = (l.numeric(), r.numeric())
            && left
            && *x != 0
            && *n >= 0
            && t == Ty::Unknown
        {
            self.literal_overflow(Expr::Binary(b));
        } else if let Some(count) = b.rhs() {
            let op = b.op_token().map_or("", |t| t.text(b.0.source));
            self.shift_count(Width::of(l), left, count, r, b.0, op);
        }
        t
    }

    /// The count `count`, typed `t`, of shift `at` (spelled `op`) whose
    /// left operand has `width`: D-LITERAL-RANGE where it is a constant at
    /// or past the width, or negative; D-TYPE-MISMATCH where it is no
    /// constant and of a signed type. One of the two, so a negative named
    /// constant of a signed type is reported once.
    fn shift_count(
        &mut self,
        width: Option<Width>,
        left: bool,
        count: Expr<'a>,
        t: &Ty,
        at: Node<'a>,
        op: &str,
    ) {
        let value = match t.numeric() {
            Ty::IntLit(n) => Some(*n),
            _ => self.const_value(count),
        };
        let Some(n) = value else {
            if let Ty::Int(it @ IntTy { signed: true, .. }) = t.numeric() {
                self.signed_shift_count(*it, count, at, op);
            }
            return;
        };
        let text = count.syntax().text().trim();
        let place = at.text().trim();
        let Some(w) = width else {
            // A literal shifted: only a negative count is refused here.
            if n < 0 {
                let d = self
                    .also_diagnostic(
                        Code::LiteralRange,
                        count.syntax(),
                        &[("value", text), ("ty", "a shift count"), ("place", place)],
                    )
                    .with_remedy("use a count of 0 or more");
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            return;
        };
        let bits = i64::from(w.bits);
        if (0..bits).contains(&n) {
            return;
        }
        let ty = format!("a shift count of {}", w.name);
        let max = (bits - 1).to_string();
        let left_over = if w.signed && !left {
            format!("only the sign of {} {}", w.article(), w.name)
        } else {
            format!("no bits of {} {}", w.article(), w.name)
        };
        let d = self
            .diagnostic(
                Code::LiteralRange,
                count.syntax().range().0,
                count.syntax().range().1,
                &[
                    ("value", text),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", place),
                ],
            )
            .with_remedy(format!(
                "use a count from 0 to {max}: a shift by {bits} or more leaves {left_over}"
            ));
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-TYPE-MISMATCH at `count`, of signed type `it`, the count of shift
    /// `at` (spelled `op`): the remedy writes the shift with the count cast
    /// to the unsigned type of its width.
    fn signed_shift_count(&mut self, it: IntTy, count: Expr<'a>, at: Node<'a>, op: &str) {
        let text = count.syntax().text().trim();
        let unsigned = IntTy {
            signed: false,
            bits: it.bits,
        };
        let (s, e) = (at.range().0, count.syntax().range());
        let whole = at.text();
        // `as` binds tighter than any binary operator, so a count that is
        // one is parenthesized first (review rv29 F3).
        let operand = if crate::mismatch::binds_tighter_than_as(count) {
            one_line(text)
        } else {
            format!("({})", one_line(text))
        };
        let cast = format!("{} ({operand} as {unsigned})", one_line(&whole[..e.0 - s]));
        let or = if matches!(count, Expr::Name(_)) {
            format!("make {text} unsigned")
        } else {
            "use an unsigned count".to_owned()
        };
        let (got, place) = (it.to_string(), format!("count of {op}"));
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                e.0,
                e.1,
                &[
                    ("want", "an unsigned integer"),
                    ("place", &place),
                    ("got", &got),
                    ("expr", text),
                ],
            )
            .with_remedy(format!("{} (interpreter-checked), or {or}", cast.trim()));
        crate::shadow::judge_site(&mut self.out.diags, d);
    }

    /// D-TYPE-MISMATCH at the first operand of a shift spelled `op` that
    /// is a known type of no row (04 §6: a shift keeps its left operand's
    /// type, a number, shifting a fixed-point value's raw bits, and its
    /// count is an unsigned integer; review rv37 F7: `n << f` and `n << b`
    /// checked clean, and `n = b << 1` was typed `bool`). A fixed-point count's remedy rounds (question
    /// 213). Whether one was reported.
    fn shift_operands_refused(
        &mut self,
        (lhs, l): (Option<Expr<'a>>, &Ty),
        (rhs, r): (Option<Expr<'a>>, &Ty),
        op: &str,
    ) -> bool {
        self.shift_operand_nodes_refused((lhs.map(|e| e.syntax()), l), (rhs, r), op)
    }

    /// [`Self::shift_operands_refused`] with the left operand a node, a
    /// compound assignment's place.
    #[inline(never)]
    fn shift_operand_nodes_refused(
        &mut self,
        (lhs, l): (Option<Node<'a>>, &Ty),
        (rhs, r): (Option<Expr<'a>>, &Ty),
        op: &str,
    ) -> bool {
        // A fixed-point value shifts its raw bits (04 §6); a fixed-point
        // literal is literal_shifted's.
        let shifts = |t: &Ty| {
            crate::binary::takes_bits(t)
                || matches!(
                    t,
                    Ty::Fx | Ty::Px | Ty::FixedLit | Ty::Optional(_) | Ty::Unit
                )
        };
        if !shifts(l.numeric()) {
            if let Some(n) = lhs {
                self.not_an_integer(op, n, l.numeric());
            }
            return true;
        }
        let (r, Some(count)) = (r.numeric(), rhs) else {
            return false;
        };
        if crate::binary::takes_bits(r) || matches!(r, Ty::Optional(_) | Ty::Unit) {
            return false;
        }
        let got = r.clone().defaulted().to_string();
        let place = format!("count of {op}");
        let (start, end) = count.syntax().range();
        let d = self.diagnostic(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", "an unsigned integer"),
                ("place", &place),
                ("got", &got),
                ("expr", count.syntax().text()),
            ],
        );
        let d = if matches!(r, Ty::Fx | Ty::Px | Ty::FixedLit) {
            self.rounded(d, IntTy::U8, r, count)
        } else {
            d.with_remedy("write an unsigned integer count")
        };
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// The constant checks of compound assignment `a`, `place op= value`,
    /// its place typed `target` and its value `v`.
    #[inline(never)]
    pub(crate) fn compound_constant(&mut self, a: AssignStmt<'a>, op: BinOp, target: &Ty, v: &Ty) {
        let Some(value) = a.value() else { return };
        match op {
            BinOp::Div | BinOp::Rem => self.divides_by_zero(a.0, Some(value), v),
            BinOp::Shl | BinOp::Shr => {
                let spelled = if op == BinOp::Shl { "<<=" } else { ">>=" };
                let place = a.place().map(|p| p.0);
                if self.shift_operand_nodes_refused((place, target), (Some(value), v), spelled) {
                    return;
                }
                self.shift_count(Width::of(target), op == BinOp::Shl, value, v, a.0, spelled);
            }
            _ => {}
        }
    }
}

/// `text` as one line for a remedy, rebuilt from its tokens: comments
/// dropped, and each run of whitespace, line breaks and comments between
/// two tokens one space.
pub(crate) fn one_line(text: &str) -> String {
    let (tokens, _) = ldh_syntax::lex(text);
    let mut out = String::new();
    let mut gap = false;
    for t in tokens {
        if t.kind.is_trivia() {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push_str(&text[t.start..t.end()]);
    }
    out
}
