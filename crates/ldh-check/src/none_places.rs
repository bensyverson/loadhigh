//! `none` outside a binary operator where no optional meets it (review
//! rv64b F6): D-TYPE-MISMATCH at each `none`, plain or among an `if`'s
//! literal values, worded as the elaborator words it
//! (elab/none_positions.rs). A unary operand (`-none` a number, `~none` an
//! integer, `!none` a `bool`), a numeric built-in's argument (`abs(none)`
//! a number), `min` or `max` beside a typed argument (its type) or a
//! literal (a number), an array literal's element beside a typed one (its
//! type), and an untyped local's `if` of literals that holds `none` beside
//! a number (each `none` a number in the value of its `if`). Each was
//! accepted: none_operand.rs judged binary operands only.

use ldh_syntax::ast::{Arg, Expr};

use crate::check::Checker;
use crate::mismatch::is_none;
use crate::operand_ifs::unparen;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Whether the operand `o` of a unary operator is or holds `none` (the
    /// elaborator's D-TYPE-MISMATCH).
    #[inline(never)]
    pub(crate) fn none_unary(&mut self, o: Expr<'a>) -> bool {
        !self.literal_nones(o).is_empty()
    }

    /// Whether a call of built-in `name` (`abs`, `floor`, `ceil`, `round`,
    /// `sign`, or `min` or `max` of two) has an argument that is or holds
    /// `none` (the elaborator's D-TYPE-MISMATCH).
    #[inline(never)]
    pub(crate) fn none_builtin_args(&mut self, name: &str, args: &[Arg<'a>]) -> bool {
        let values: Vec<Option<Expr<'a>>> = args.iter().map(|a| a.value()).collect();
        match (name, values.as_slice()) {
            ("abs" | "floor" | "ceil" | "round" | "sign", [Some(x)]) => {
                !self.literal_nones(*x).is_empty()
            }
            ("min" | "max", [Some(a), Some(b)]) => {
                !(self.literal_nones(*a).is_empty() && self.literal_nones(*b).is_empty())
            }
            _ => false,
        }
    }

    /// Whether the initializer `e` of a local with no written type is an
    /// `if` of literals holding `none` beside a number (the elaborator's
    /// D-TYPE-MISMATCH, 08 Revision 124). An `if` of nothing but `none`s is
    /// not one.
    #[inline(never)]
    pub(crate) fn none_in_untyped_if(&mut self, e: Expr<'a>) -> bool {
        let e = unparen(e);
        if !self.literal_if(e) {
            return false;
        }
        let arms = self.if_arms(e);
        let none = |(v, _): &(Expr<'a>, Ty)| is_none(unparen(*v));
        !arms.iter().all(none) && arms.iter().any(none)
    }
}
