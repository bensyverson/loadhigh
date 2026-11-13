//! `none` as a plain binary operand beside a value that is not optional
//! (`n + none`, `n == none`, `b && none`, `n << none`): D-TYPE-MISMATCH at
//! the `none`, expected as its partner's type, as the elaborator types a
//! side that cannot be typed alone by its partner (part 12 ▸ Typing; leaf
//! `U1MzwO`). 08 Revision 116 refused the compound form, `n += none`
//! (mismatch.rs ▸ compound_none); the plain one was accepted. Worded as the
//! elaborator words each: an arithmetic or bitwise operand (`operand of
//! +`), a scaled vector's component (`p * none` expects `px`), a
//! comparison's other side (`a comparison with n`), a shift's count
//! (`count of <<`). `none` on the left of a shift and `none` on both sides
//! are left to the elaborator, which asks for an annotation there.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp};

use crate::check::Checker;
use crate::mismatch::is_none;
use crate::operand_ifs::unparen;
use crate::ty::Ty;

/// The remedy for `none` as an operand of `&&` or `||`, in both checkers:
/// 08's "convert it (as)" cannot be followed, since no `as` turns `none`
/// into a `bool`.
pub(crate) const NONE_IN_LOGIC: &str = "write a bool here; none is no bool";

/// Whether `place` is an operand of `&&` or `||`, as both checkers word it.
pub(crate) fn logic_operand(place: &str) -> bool {
    matches!(place, "operand of &&" | "operand of ||")
}

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH where one side of `b` is `none` and the other, of
    /// type `l` or `r`, is a known value that is not optional. True when
    /// reported. Out of line: `binary_level` is on the nested-call cycle,
    /// so its own frame is the stack's budget (project/gotchas.md).
    #[inline(never)]
    pub(crate) fn none_operand(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        let (Some(op), Some(le), Some(re)) = (b.op(), b.lhs(), b.rhs()) else {
            return false;
        };
        let (le, re) = (unparen(le), unparen(re));
        let (none, partner, ty, left) = match (is_none(le), is_none(re)) {
            (false, true) => (re, le, l, false),
            (true, false) => (le, re, r, true),
            _ => return false,
        };
        // A reference not optional beside `none` is D-NEVER-NONE's
        // (optional_conds.rs): it is known to exist, so the test is moot.
        if matches!(ty, Ty::Optional(_) | Ty::Unknown | Ty::Unit) || ty.is_actor_ref() {
            return false;
        }
        let op_text = b.op_token().map_or("", |t| t.text(b.0.source));
        // A shift's count takes 08's own remedy, as the elaborator gives it;
        // a `bool` operand of `&&` or `||` takes [`NONE_IN_LOGIC`].
        let plain = match op {
            BinOp::Range | BinOp::RangeIncl => return false,
            BinOp::Shl | BinOp::Shr if left => return false,
            BinOp::Shl | BinOp::Shr => Some(("an unsigned integer", "count", None)),
            BinOp::And | BinOp::Or if *ty == Ty::Bool => {
                Some(("bool", "operand", Some(NONE_IN_LOGIC)))
            }
            _ => None,
        };
        if let Some((want, place, remedy)) = plain {
            let (start, end) = none.syntax().range();
            let place = format!("{place} of {op_text}");
            let d = self.diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", want),
                    ("place", &place),
                    ("got", "none"),
                    ("expr", "none"),
                ],
            );
            let d = match remedy {
                Some(r) => d.with_remedy(r),
                None => d,
            };
            crate::shadow::judge_site(&mut self.out.diags, d);
            return true;
        }
        let (want, place) = match op {
            op if op.is_comparison() => {
                let with = partner.syntax().text().trim().to_owned();
                (ty.clone(), format!("a comparison with {with}"))
            }
            BinOp::Mul | BinOp::WrapMul | BinOp::Div if matches!(ty, Ty::V2 | Ty::Vel2) => {
                let component = if *ty == Ty::V2 { Ty::Px } else { Ty::Fx };
                (component, format!("operand of {op_text}"))
            }
            _ => (ty.clone(), format!("operand of {op_text}")),
        };
        self.check_mismatch(&want, &Ty::Unknown, none, &place)
    }
}
