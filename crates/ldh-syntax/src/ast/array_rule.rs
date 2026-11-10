//! The view of an array written as a rule, `[for NAME in A..B: EXPR]`
//! (rulings ▸ Thirty-third round 1, open question 69).

use super::Name;
use super::expr::{ArrayRule, Expr, exprs_of};

impl<'a> ArrayRule<'a> {
    /// The name the rule binds, `i` in `[for i in 0..N: e]`.
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1).filter(|w| w.text != "in")
    }

    /// The first value of the name, `A`.
    pub fn from(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }

    /// The bound the name stops before, `B`.
    pub fn to(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).nth(1)
    }

    /// The expression evaluated for each value of the name.
    pub fn body(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).nth(2)
    }
}
