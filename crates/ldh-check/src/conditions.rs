//! Conditions as clauses (rulings ▸ Forty-seventh round 8, 9 and 13; 02 ▸
//! Notes): the `if` statement, whose branches chain clauses, and `guard`.
//!
//! What this part checks is what the forms had before they chained: a test
//! is checked as an `if`'s condition was, and `let x = e` as `if let`'s
//! was, each clause seeing the bindings before it. The rest is leaf
//! `VFAGKn`'s checker half, at the seams named below: `let b` neither types
//! nor narrows `b` ([`Checker::unwrap_clause`]), and a guard's `else` is
//! not yet required to leave, so no binding or test of a guard narrows
//! what follows it ([`Checker::guard_stmt`]).

use ldh_syntax::ast::{Clause, Expr, GuardStmt, IfStmt, LetClause, Pattern, UnwrapClause};

use crate::check::{Checker, LocalKind};
use crate::patterns::PatternAt;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// `if CLAUSES { } else if CLAUSES { } else { }`: each branch's
    /// clauses, then its block, in one scope that ends with the branch.
    #[inline(never)]
    pub(crate) fn if_stmt(&mut self, i: IfStmt<'a>) {
        for b in i.if_branches() {
            let guards = self.guarded.len();
            self.push();
            for c in b.clauses {
                self.clause(c, true, "if let");
            }
            self.block(b.block);
            self.pop();
            self.guarded.truncate(guards);
        }
    }

    /// One clause, in the current scope; `guards`: a test's `K.alive`
    /// guards what follows it; `decl` names a binding's declaration.
    fn clause(&mut self, c: Clause<'a>, guards: bool, decl: &str) -> Option<(Pattern<'a>, Ty)> {
        match c {
            Clause::Test(e) => {
                self.test_clause(e, guards);
                None
            }
            Clause::Bind(l) => self.bind_clause(l, decl),
            Clause::Unwrap(u) => {
                self.unwrap_clause(u);
                None
            }
        }
    }

    fn test_clause(&mut self, e: Expr<'a>, guards: bool) {
        self.expr(e);
        if guards {
            self.collect_guards(e);
        }
    }

    /// `let PATTERN = e`, as `if let` binds: the pattern takes the value
    /// of the optional `e` (check.rs ▸ `Stmt::IfLet`). Gives the pattern
    /// and its type.
    fn bind_clause(&mut self, l: LetClause<'a>, decl: &str) -> Option<(Pattern<'a>, Ty)> {
        let v = l.value().map_or(Ty::Unknown, |e| self.expr(e));
        let inner = match v {
            Ty::Optional(t) => *t,
            t => t,
        };
        let p = l.pattern()?;
        self.bind_pattern(p, &inner, PatternAt::Binding, LocalKind::Let, decl);
        Some((p, inner))
    }

    /// Seam for leaf `VFAGKn`'s checker half: `let b` (rulings ▸
    /// Forty-seventh round 8) should resolve `b`, refuse a `b` that is not
    /// optional, and narrow it where the clause holds, with no
    /// D-SHADOWS-LOCAL. Until then nothing is bound or narrowed, so `b`
    /// stays the optional it was and every use of it is judged unchecked:
    /// a refusal too many, never an acceptance.
    fn unwrap_clause(&mut self, _u: UnwrapClause<'a>) {}

    /// `guard CLAUSES else { }`: the clauses, each seeing the bindings
    /// before it, then the `else` block, which sees none of them, then
    /// the bindings again for the rest of the enclosing block (rulings ▸
    /// Forty-seventh round 9). Seam for leaf `VFAGKn`'s checker half: the
    /// `else` must leave, which is not checked yet, so a test's `K.alive`
    /// guards nothing after the guard.
    #[inline(never)]
    pub(crate) fn guard_stmt(&mut self, g: GuardStmt<'a>) {
        self.push();
        let bound: Vec<(Pattern<'a>, Ty)> = g
            .clauses()
            .into_iter()
            .filter_map(|c| self.clause(c, false, "guard let"))
            .collect();
        self.pop();
        if let Some(b) = g.else_block() {
            self.block(b);
        }
        for (p, ty) in bound {
            self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "guard let");
        }
    }
}
