//! A `wait N`'s count (04 §4: `wait N`, N ≥ 1, counts ticks; leaf
//! `1RMWGH`): an unsigned integer. A count of another type is
//! D-TYPE-MISMATCH (a signed one could be negative, which no tick count
//! is), and a negative constant or one past `u32` D-LITERAL-RANGE; `wait 0` is the effect
//! pass's (D-WAIT-ZERO).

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
            return;
        };
        let t = self.expr(e);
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
                self.out.diags.push(d);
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
                self.out.diags.push(d);
            }
            other => {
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
        }
    }
}
