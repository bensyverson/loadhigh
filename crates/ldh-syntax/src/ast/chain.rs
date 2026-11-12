//! The views of optional chaining, `b?.vx`, and the default operator,
//! `a ?? d` (rulings ▸ Fifty-first round 12 and 16; 02 ▸ Notes ▸ Optional
//! chaining).

use crate::token::Token;

use super::Name;
use super::expr::{CoalesceExpr, Expr, OptFieldExpr, last_word, nth_expr};

impl<'a> OptFieldExpr<'a> {
    pub fn base(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    pub fn name(&self) -> Option<Name<'a>> {
        last_word(self.0)
    }
}

impl<'a> CoalesceExpr<'a> {
    /// The `??` token.
    pub fn op_token(&self) -> Option<Token> {
        self.0.tokens().next()
    }

    /// The value that may be none.
    pub fn lhs(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 0)
    }

    /// The default: an expression, or the next `??` of a chain of them.
    pub fn rhs(&self) -> Option<Expr<'a>> {
        nth_expr(self.0, 1)
    }
}
