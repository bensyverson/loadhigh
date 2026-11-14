//! Conditions as clauses (rulings ▸ Forty-seventh round 8, 9 and 13; 02 ▸
//! Notes): the `if` statement, whose branches chain clauses, and `guard`.
//!
//! A test is checked as an `if`'s condition was, and `let x = e` as `if
//! let`'s was, each clause seeing the bindings before it. `let b` keeps
//! `b` the optional it is here: the flow walk (optional_flow.rs) unwraps it
//! where the clause holds, the one narrowing left since rulings ▸
//! Seventy-sixth round 1, so a wait ends it (Forty-seventh round 14). A guard's
//! `else` must leave (optional_clauses.rs ▸ else_block), so its bindings
//! and its tests' `K.alive` guards last to the end of the enclosing block.
//! A `let` clause of a value that is never none is D-NEVER-NONE (rulings ▸
//! Forty-ninth round 25), and so is a `none =>` arm of a match on one: the
//! elaborator's (elab/never_none.rs).

use ldh_syntax::ast::{
    Clause, Expr, GuardStmt, IfLetStmt, IfStmt, LetClause, Pattern, UnwrapClause,
};

use crate::check::{Checker, LocalKind};
use crate::patterns::PatternAt;
use crate::program::Resolution;
use crate::symbols::Def;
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
                self.unwrap_clause(u, decl);
                None
            }
        }
    }

    fn test_clause(&mut self, e: Expr<'a>, guards: bool) {
        self.condition(e);
        if guards {
            self.collect_guards(e);
        }
    }

    /// `let PATTERN = e`, as `if let` binds: the pattern takes the value
    /// of the optional `e` (check.rs ▸ `Stmt::IfLet`). Gives the pattern
    /// and its type.
    fn bind_clause(&mut self, l: LetClause<'a>, decl: &str) -> Option<(Pattern<'a>, Ty)> {
        let v = l.value().map_or(Ty::Unknown, |e| self.expr(e));
        let p = l.pattern()?;
        let inner = match v {
            Ty::Optional(t) => *t,
            t => t,
        };
        self.bind_pattern(p, &inner, PatternAt::Binding, LocalKind::Let, decl);
        Some((p, inner))
    }

    /// `if let x = v { … } else { … }`, the one-clause form: as a clause
    /// binds, in a scope that ends with its block.
    #[inline(never)]
    pub(crate) fn if_let_stmt(&mut self, i: IfLetStmt<'a>) {
        let v = i.value().map_or(Ty::Unknown, |e| self.expr(e));
        let inner = match v {
            Ty::Optional(t) => *t,
            t => t,
        };
        self.push();
        if let Some(p) = i.pattern() {
            self.bind_pattern(p, &inner, PatternAt::Binding, LocalKind::Let, "if let");
        }
        if let Some(b) = i.then_block() {
            self.block(b);
        }
        self.pop();
        if let Some(b) = i.else_block() {
            self.block(b);
        }
    }

    /// `let b` (rulings ▸ Forty-seventh round 8): `b` must be a local or a
    /// parameter. Its type and what it is are recorded at the clause, for
    /// the flow walk, which narrows it and refuses it where it cannot be
    /// none (D-NEVER-NONE, Forty-eighth round 26). A field or a top-level
    /// `var` is narrowed only within one statement (03 ▸ Optional
    /// references), so unwrapping one under its own name is refused.
    fn unwrap_clause(&mut self, u: UnwrapClause<'a>, decl: &str) {
        let Some(name) = u.name() else { return };
        let key = self.key(u.0);
        if let Some(l) = self.local(name.text) {
            let r = match l.kind {
                LocalKind::Param { .. } => Resolution::Param,
                _ => Resolution::Local,
            };
            let ty = l.ty.clone();
            self.note_unwrapped(name.text, decl);
            self.out.expr_types.insert(key, ty);
            self.out.resolutions.insert(key, r);
            // D-NEVER-NONE for a value that is no optional is the
            // elaborator's (elab/never_none.rs), a reference's the flow
            // walk's (optional_never.rs).
            return;
        }
        let (what, r) = if self.owner_field(name.text).is_some() {
            ("field", Resolution::OwnerField)
        } else if self.syms.def(name.text) == Some(Def::Var) {
            ("top-level var", Resolution::Item(Def::Var))
        } else {
            // A constant or a callable is never none: the elaborator's
            // D-NEVER-NONE (elab/never_none.rs).
            if self.syms.def(name.text).is_none() {
                self.report_undeclared(name.text, name.token.start, name.token.end());
            }
            return;
        };
        // D-UNWRAP-NOT-LOCAL is the Core resolver's (owners.rs ▸
        // elaborator_only).
        self.out.resolutions.insert(key, r);
        let _ = (what, decl);
    }

    /// Notes that a `let` clause of form `decl` unwrapped the local
    /// `name` in the current scope: a `let` there (rulings ▸ Seventy-eighth
    /// round 1; write.rs ▸ place).
    fn note_unwrapped(&mut self, name: &'a str, decl: &str) {
        let form = if decl == "guard let" {
            "guard let"
        } else {
            "if let"
        };
        self.unwrapped.push((self.scopes.len(), name, form));
    }

    /// `guard CLAUSES else { }`: the clauses, each seeing the bindings
    /// before it, then the `else` block, which sees none of them and must
    /// leave, then the bindings again, and the tests' `K.alive` guards,
    /// for the rest of the enclosing block (rulings ▸ Forty-seventh round
    /// 9).
    #[inline(never)]
    pub(crate) fn guard_stmt(&mut self, g: GuardStmt<'a>) {
        let clauses = g.clauses();
        self.push();
        let bound: Vec<(Pattern<'a>, Ty)> = clauses
            .iter()
            .filter_map(|c| self.clause(*c, false, "guard let"))
            .collect();
        self.pop();
        if let Some(b) = g.else_block() {
            self.block(b);
        }
        for (p, ty) in bound {
            self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "guard let");
        }
        for c in &clauses {
            if let Clause::Unwrap(u) = c
                && let Some(name) = u.name()
                && self.local(name.text).is_some()
            {
                self.note_unwrapped(name.text, "guard let");
            }
        }
        for c in clauses {
            if let Clause::Test(e) = c {
                self.collect_guards(e);
            }
        }
    }
}

/// Why a value of type `v`, which has no none, is never none.
pub(crate) fn value_why(v: &Ty) -> String {
    match v {
        Ty::IntLit(_) | Ty::FixedLit => "it is a number".to_owned(),
        t => format!("its type is {t}"),
    }
}
