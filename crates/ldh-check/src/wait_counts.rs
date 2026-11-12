//! A `wait N`'s count (04 §4: `wait N`, N ≥ 1, counts ticks; leaf
//! `1RMWGH`): an unsigned integer. A count of another type is
//! D-TYPE-MISMATCH (a signed one could be negative, which no tick count
//! is), and a negative constant or one past `u32` D-LITERAL-RANGE; a
//! constant 0, written or a top-level `let` folded to it, D-WAIT-ZERO
//! (review rv28 F4; the effects pass judged only the written `wait 0`).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, Node};

use crate::check::Checker;
use crate::ty::{IntTy, Ty};

/// D-LITERAL-RANGE's remedy for a count of ticks past `u32`, in `wait`
/// and in a handler's `every` (every_zero.rs).
pub(crate) fn count_past_u32(d: Diagnostic) -> Diagnostic {
    d.with_remedy("write a count from 1 to 4294967295")
}

impl<'a> Checker<'a, '_> {
    /// D-WAIT-ZERO at wait statement `n` whose count `e`, typed `t`, is a
    /// constant 0 (`wait 0`, `wait (0)`, or a top-level `let` the checker
    /// folds to 0: const_values.rs). Whether it reported.
    fn waits_zero(&mut self, n: Node<'a>, e: Expr<'a>, t: &Ty) -> bool {
        let zero = match t.numeric() {
            Ty::IntLit(v) => *v == 0,
            _ => self.const_value(e) == Some(0),
        };
        if !zero {
            return false;
        }
        let text = e.syntax().text().trim();
        let d = self.diagnostic(Code::WaitZero, n.range().0, n.range().1, &[]);
        let d = if text == "0" {
            d
        } else {
            d.with_remedy(format!("delete it, or yield: {text} is 0"))
        };
        self.out.diags.push(d);
        true
    }

    /// Checks wait statement `n`: its count when it is `wait N`, its parts
    /// as any statement's otherwise (`wait until c`, `wait press b`).
    /// Out of line, so `other`'s frame stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn wait_stmt(&mut self, n: Node<'a>) {
        let counted = !n
            .tokens()
            .any(|t| matches!(t.text(n.source), "until" | "press" | "release"));
        let count = n.children().find_map(Expr::cast);
        let (true, Some(e)) = (counted, count) else {
            self.descend(n);
            if let Some(c) = count
                && n.tokens().any(|t| t.text(n.source) == "until")
            {
                self.typed_condition(c);
            }
            return;
        };
        let t = self.expr(e);
        if self.waits_zero(n, e, &t) {
            return;
        }
        match t.numeric() {
            Ty::Unknown | Ty::Int(IntTy { signed: false, .. }) => {}
            // A count is at most a `u32` (question 342).
            Ty::IntLit(v) if *v > i64::from(u32::MAX) => {
                let d = count_past_u32(self.diagnostic(
                    Code::LiteralRange,
                    e.syntax().range().0,
                    e.syntax().range().1,
                    &[
                        ("value", e.syntax().text()),
                        ("ty", "a count of ticks"),
                        ("max", "4294967295"),
                        ("place", n.text()),
                    ],
                ));
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            Ty::IntLit(v) if *v >= 0 => {}
            Ty::IntLit(_) => {
                let place = n.text();
                let d = self
                    .also_diagnostic(
                        Code::LiteralRange,
                        e.syntax(),
                        &[
                            ("value", e.syntax().text()),
                            ("ty", "a count of ticks"),
                            ("place", place),
                        ],
                    )
                    .with_remedy("write a count of 1 or more");
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            // A fixed-point count names rounding as any integer place
            // does (question 213; review rv37 F11): to a `u8` from an
            // `fx`, a `u16` from a `px`, which hold their whole parts.
            fixed @ (Ty::Fx | Ty::Px | Ty::FixedLit) => {
                let to = if *fixed == Ty::Px {
                    IntTy::U16
                } else {
                    IntTy::U8
                };
                let got = fixed.clone().defaulted().to_string();
                let (start, end) = e.syntax().range();
                let d = self.diagnostic(
                    Code::TypeMismatch,
                    start,
                    end,
                    &[
                        ("want", "an unsigned integer"),
                        ("place", "count of wait"),
                        ("got", &got),
                        ("expr", e.syntax().text()),
                    ],
                );
                let d = self.rounded(d, to, fixed, e);
                crate::shadow::judge_site(&mut self.out.diags, d);
            }
            other if !crate::shadow::ON => {
                let got = other.clone().defaulted().to_string();
                self.report_at(
                    Code::TypeMismatch,
                    e.syntax(),
                    &[
                        ("want", "an unsigned integer"),
                        ("place", "count of wait"),
                        ("got", &got),
                        ("expr", e.syntax().text()),
                    ],
                );
            }
            _ => {}
        }
    }
}
