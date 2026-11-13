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
//! Forty-ninth round 25), and so is a `none =>` arm of a match on one.

use ldh_diag::Code;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Clause, Expr, GuardStmt, IfLetStmt, IfStmt, LetClause, Node, Pattern, PatternShape,
    UnwrapClause,
};

use crate::check::{Checker, LocalKind};
use crate::optional_flow::never::{Form, wording};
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
        if let Some(e) = l.value() {
            self.non_optional_bind(l.0, p, e, &v);
        }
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
        if let (Some(p), Some(e)) = (i.pattern(), i.value()) {
            let at = i.0.child(NodeKind::LetClause).unwrap_or(i.0);
            self.non_optional_bind(at, p, e, &v);
        }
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

    /// D-NEVER-NONE where `let p = e` binds a value of known type `v` that
    /// is not an optional, so it always holds (rulings ▸ Forty-ninth round
    /// 25: `if let x = 5` is refused). A pattern that can fail to match
    /// (`let .Heal(t) = a`) is a test of its own and stays legal; a
    /// reference named alone is the flow walk's to judge, since a wait may
    /// have ended it (optional_never.rs).
    #[inline(never)]
    fn non_optional_bind(&mut self, at: Node<'a>, p: Pattern<'a>, e: Expr<'a>, v: &Ty) {
        let reference = matches!(v, Ty::Kind(_) | Ty::Protocol(_));
        if !v.is_known()
            || matches!(v, Ty::Optional(_) | Ty::Unit)
            || !irrefutable(p)
            || (reference && matches!(e, Expr::Name(_)))
        {
            return;
        }
        let s = e.syntax().text().trim();
        let form = Form::Bind(p.0.text().trim());
        self.never_none_at(at, s, &value_why(v), &form, reference);
    }

    /// D-NEVER-NONE at the first `none =>` arm of match `m` whose subject
    /// is of known type `v`, a type with no none (an enum, a row, a number:
    /// rulings ▸ Forty-ninth round 23 and 25), as [`Self::non_optional_bind`]
    /// judges `let p = e`. A reference named alone is the flow walk's to
    /// judge (optional_never.rs ▸ judge_none_arm).
    #[inline(never)]
    pub(crate) fn none_arm_of_value(&mut self, m: ldh_syntax::ast::MatchStmt<'a>, v: &Ty) {
        let Some(e) = m.scrutinee() else { return };
        let reference = matches!(v, Ty::Kind(_) | Ty::Protocol(_));
        if !v.is_known()
            || matches!(v, Ty::Optional(_) | Ty::Unit)
            || (reference && matches!(e, Expr::Name(_)))
        {
            return;
        }
        let none = m
            .arms()
            .filter_map(|a| a.pattern())
            .find(|p| p.0.text().trim() == "none");
        if let Some(p) = none {
            let s = e.syntax().text().trim();
            self.never_none_at(p.0, s, &value_why(v), &Form::NoneArm, reference);
        }
    }

    /// D-NEVER-NONE at `at`, `s` being `why` never none, in `form`.
    fn never_none_at(
        &mut self,
        at: Node<'a>,
        s: &str,
        why: &str,
        form: &Form<'_>,
        reference: bool,
    ) {
        let (test, outcome, action) = wording(form, s, reference);
        self.report_at(
            Code::NeverNone,
            at,
            &[
                ("subject", s),
                ("why", why),
                ("test", &test),
                ("outcome", outcome),
                ("action", &action),
            ],
        );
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
            self.out.expr_types.insert(key, ty.clone());
            self.out.resolutions.insert(key, r);
            // A reference is the flow walk's to judge (optional_never.rs).
            if ty.is_known() && !matches!(ty, Ty::Optional(_) | Ty::Kind(_) | Ty::Protocol(_)) {
                self.never_none_at(u.0, name.text, &value_why(&ty), &Form::Unwrap, false);
            }
            return;
        }
        let (what, r) = if self.owner_field(name.text).is_some() {
            ("field", Resolution::OwnerField)
        } else if self.syms.def(name.text) == Some(Def::Var) {
            ("top-level var", Resolution::Item(Def::Var))
        } else {
            match self.syms.def(name.text) {
                None => self.report_undeclared(name.text, name.token.start, name.token.end()),
                Some(d) => self.unwrap_declaration(u, name.text, d),
            }
            return;
        };
        self.out.resolutions.insert(key, r);
        let new = if name.text == "t" { "s" } else { "t" };
        let example = match decl {
            "guard let" => format!("guard let {new} = {} else {{ … }}", name.text),
            _ => format!("if let {new} = {} {{ … }}", name.text),
        };
        self.report(
            Code::UnwrapNotLocal,
            name.token.start,
            name.token.end(),
            &[("name", name.text), ("what", what), ("example", &example)],
        );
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

    /// The form of the `let` clause (`if let`, `guard let`) that unwrapped
    /// the local `name` means here, in a scope still open; None where none
    /// did, or a local declared inside that scope hides the one it did.
    pub fn unwrapped_by(&self, name: &str) -> Option<&'static str> {
        let depth = self.local_depth(name)?;
        self.unwrapped
            .iter()
            .rev()
            .find(|(d, n, _)| *n == name && *d >= depth)
            .map(|(.., form)| *form)
    }

    /// D-LET-REASSIGNED at place `at`, which assigns `name`, a name an `if
    /// let` or `guard let` unwrapped: a `let` (rulings ▸ Seventy-eighth
    /// round 1), worded as the elaborator words it (elab/place_base.rs).
    #[inline(never)]
    pub(crate) fn unwrapped_reassigned(&mut self, at: ldh_syntax::ast::Node<'a>, name: &str) {
        if crate::shadow::ON {
            return;
        }
        let guard = self.unwrapped_by(name) == Some("guard let");
        let binder = self
            .taken
            .at(self.parse, self.file, at.range().0)
            .fresh(crate::optional_remedy::rebind_name(name));
        let remedy = crate::optional_remedy::unwrapped_reassigned(name, guard, &binder);
        let (start, end) = at.range();
        let d = self
            .diagnostic(Code::LetReassigned, start, end, &[("name", name)])
            .with_remedy(remedy);
        self.out.diags.push(d);
    }

    /// `let b` where `b` names declaration `d`, no variable: a constant or
    /// a callable is never none (review rv26 F6). A kind's name, a module's
    /// and an imported name are not judged here.
    fn unwrap_declaration(&mut self, u: UnwrapClause<'a>, name: &str, d: Def) {
        let why = match d {
            Def::Const => match self.syms.global(name) {
                Some(t) if t.is_known() && !matches!(t, Ty::Optional(_)) => value_why(t),
                _ => return,
            },
            Def::Fn => "it names a fn".to_owned(),
            Def::Proc => "it names a proc".to_owned(),
            Def::Task => "it names a task".to_owned(),
            _ => return,
        };
        self.never_none_at(u.0, name, &why, &Form::Unwrap, false);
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

/// Whether pattern `p` matches every value: a binder, `_`, or a tuple of
/// them.
fn irrefutable(p: Pattern<'_>) -> bool {
    match p.shape() {
        PatternShape::Wildcard => true,
        PatternShape::Path { path, subs: None } => path.len() == 1,
        PatternShape::Tuple(ps) => ps.into_iter().all(irrefutable),
        _ => false,
    }
}

/// Why a value of type `v`, which has no none, is never none.
pub(crate) fn value_why(v: &Ty) -> String {
    match v {
        Ty::IntLit(_) | Ty::FixedLit => "it is a number".to_owned(),
        t => format!("its type is {t}"),
    }
}
