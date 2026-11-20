//! Statements and their scopes, as today's checker opens them: a block is
//! a scope; an `if` branch's clauses and block share one that ends with
//! the branch; a guard's binders are bound in a scope its `else` does not
//! see, then again in the enclosing block (conditions.rs ▸ guard_stmt); a
//! `for` binder and a `match` arm's binders have a scope of their own.

use ldh_diag::Code;

use super::super::stmt::{
    ArmBody, Block, Clause, Pattern, PatternKind, Stmt, StmtKind, WaitFor, played_origin,
};
use super::super::tree::{ExprKind, Ident, Wait};
use super::{LocalKind, Res, Resolver, Takes};

/// A guard's clauses' word (`guard let b = …`).
const GUARD_LET: &str = "guard let";
impl<'a> Resolver<'a, '_> {
    /// The names a `suspend` freezes (04 ▸ 5): each one's resolution, for
    /// the elaborator's D-TYPE-MISMATCH at one that is no pool or kind,
    /// and D-UNKNOWN-NAME at one nothing declares, which no check of the
    /// walk reports (review rv75a F2).
    fn suspended(&mut self, names: &[Ident<'a>]) {
        for n in names {
            let res = self.value_res(n.text);
            if res == Res::Unknown {
                self.unknown_kept(*n, Takes::Value);
            } else {
                self.record(n.text, played_origin(self.file, *n), res);
            }
        }
    }

    /// A block in a scope of its own.
    pub fn block(&mut self, b: &Block<'a>) {
        self.scopes.push();
        self.stmts(&b.stmts);
        self.scopes.pop();
    }

    /// Statements in the current scope (an owner's script, a test's body).
    pub fn stmts(&mut self, stmts: &[Stmt<'a>]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt<'a>) {
        match &s.kind {
            StmtKind::Let {
                mutable,
                pattern,
                value,
                ..
            } => {
                self.opt_expr(value.as_ref());
                if *mutable {
                    self.bind_pattern_as(pattern, "var", LocalKind::Var);
                } else {
                    self.bind_pattern(pattern, "let");
                }
            }
            StmtKind::Destructure { binders, values } => {
                // Every value in the scope before the statement, then every
                // binder (part 12 ▸ The sugar table, Revision 1).
                for v in values {
                    self.expr(v);
                }
                for b in binders {
                    self.bind_pattern(b, "let");
                }
            }
            StmtKind::Assign { place, value } => {
                self.place(place);
                self.expr(value);
            }
            StmtKind::Set { place, value } => {
                self.place(place);
                self.opt_expr(value.as_ref());
            }
            StmtKind::Call(c) => self.call(c),
            StmtKind::If {
                branches,
                else_block,
            } => {
                for b in branches {
                    self.scopes.push();
                    self.clauses(&b.clauses, "if let");
                    self.block(&b.block);
                    self.scopes.pop();
                }
                self.opt_block(else_block.as_ref());
            }
            StmtKind::Guard {
                clauses,
                else_block,
            } => {
                self.scopes.push();
                self.clauses(clauses, GUARD_LET);
                let mut slots = Vec::new();
                for c in clauses {
                    if let Clause::Let {
                        pattern,
                        unwrap_in_place: false,
                        ..
                    } = c
                    {
                        self.pattern_slots(pattern, &mut slots);
                    }
                }
                self.scopes.pop();
                self.opt_block(else_block.as_ref());
                self.reuse = slots.into();
                self.rebind(clauses);
                self.reuse.clear();
            }
            StmtKind::Match { scrutinee, arms } => {
                self.opt_expr(scrutinee.as_ref());
                for arm in arms {
                    self.scopes.push();
                    if let Some(p) = &arm.pattern {
                        self.bind_pattern(p, "match");
                    }
                    self.opt_expr(arm.guard.as_ref());
                    match &arm.body {
                        ArmBody::Block(b) => self.block(b),
                        ArmBody::Value(v) => self.expr(v),
                        ArmBody::Missing => {}
                    }
                    self.scopes.pop();
                }
            }
            StmtKind::While { cond, max, body } => {
                self.expr(cond);
                self.opt_expr(max.as_ref());
                self.block(body);
            }
            StmtKind::Repeat { count, body } => {
                self.opt_expr(count.as_ref());
                self.block(body);
            }
            StmtKind::For {
                pattern,
                iterable,
                body,
            } => {
                self.opt_expr(iterable.as_ref());
                self.scopes.push();
                if let Some(p) = pattern {
                    self.bind_pattern(p, "for");
                }
                self.block(body);
                self.scopes.pop();
            }
            StmtKind::Return(e) | StmtKind::Kill(e) => self.opt_expr(e.as_ref()),
            StmtKind::Wait(WaitFor::Frames(e) | WaitFor::Until(e)) => self.opt_expr(e.as_ref()),
            StmtKind::Await(w) => self.wait(w),
            StmtKind::Race {
                blocks, finally, ..
            } => {
                for b in blocks {
                    self.block(b);
                }
                self.opt_block(finally.as_ref());
            }
            StmtKind::Spawn { spawn, else_block } => {
                self.spawn(spawn);
                self.opt_block(else_block.as_ref());
            }
            StmtKind::Emit { args, .. } => {
                for a in args {
                    self.arg(a);
                }
            }
            StmtKind::Suspend { names, body } => {
                self.suspended(names);
                self.block(body);
            }
            StmtKind::AllowTear(body) => self.block(body),
            StmtKind::Form {
                node,
                operands,
                blocks,
            } => {
                self.form_words(*node);
                for e in operands {
                    self.expr(e);
                }
                for b in blocks {
                    self.block(b);
                }
            }
            StmtKind::Wait(WaitFor::Press(_) | WaitFor::Release(_))
            | StmtKind::Break
            | StmtKind::Continue
            | StmtKind::Yield => {}
        }
    }

    pub fn opt_block(&mut self, b: Option<&Block<'a>>) {
        if let Some(b) = b {
            self.block(b);
        }
    }

    pub fn wait(&mut self, w: &Wait<'a>) {
        match w {
            Wait::Call(c) => self.call(c),
            Wait::Form { operands, .. } => {
                for e in operands {
                    self.expr(e);
                }
            }
        }
    }

    /// A condition's clauses, each binder bound in the current scope as it
    /// is met, so a later clause sees it.
    fn clauses(&mut self, clauses: &[Clause<'a>], decl: &str) {
        for c in clauses {
            match c {
                Clause::Test(e) => self.expr(e),
                Clause::Let {
                    pattern,
                    value,
                    unwrap_in_place: false,
                    ..
                } => {
                    self.opt_expr(value.as_ref());
                    if let (PatternKind::Temp(t), Some(v)) = (&pattern.kind, value) {
                        self.temp_root(*t, v);
                    }
                    // A guard binds its names again in the enclosing
                    // block, which judges them (D-MEMBER-TWICE there, not
                    // D-SHADOWS-LOCAL here over the same name).
                    self.clause_binding = decl == GUARD_LET;
                    self.bind_pattern(pattern, decl);
                    self.clause_binding = false;
                }
                Clause::Let {
                    pattern,
                    value,
                    origin,
                    unwrap_in_place: true,
                } => {
                    // The hidden value `NAME` of `let NAME = NAME`: resolved
                    // as the name it copies, before the binder narrows it;
                    // hidden, so it writes no table entry and reports
                    // nothing the clause does not.
                    if let Some(v) = value
                        && let ExprKind::Name(n) = v.kind
                    {
                        let res = self.value_res(n);
                        self.record(n, v.origin, res);
                    }
                    self.unwrap(pattern, *origin, decl)
                }
            }
        }
    }

    /// A guard's binders again, in the enclosing block, after its `else`.
    fn rebind(&mut self, clauses: &[Clause<'a>]) {
        for c in clauses {
            match c {
                Clause::Let {
                    pattern,
                    unwrap_in_place: false,
                    ..
                } => self.bind_pattern(pattern, "guard let"),
                Clause::Let {
                    pattern,
                    unwrap_in_place: true,
                    ..
                } => self.rebind_unwrap(pattern),
                Clause::Test(_) => {}
            }
        }
    }

    /// `if let NAME`: NAME must be a local or a parameter, which goes on
    /// naming the same binding (conditions.rs ▸ unwrap_clause); the clause
    /// records its resolution. A field or a `var` is D-UNWRAP-NOT-LOCAL.
    fn unwrap(&mut self, pattern: &Pattern<'a>, origin: ldh_ir::ast::Origin, decl: &str) {
        let PatternKind::Name(Ident { text: name, span }) = pattern.kind else {
            return;
        };
        let res = self.value_res(name);
        let what = match res {
            Res::Local(_) | Res::Param(_) => {
                self.record(name, origin, res);
                self.rebind_unwrap(pattern);
                return;
            }
            Res::OwnerField => "field",
            Res::Item(crate::symbols::Def::Var) => "top-level var",
            Res::Unknown => {
                self.unknown(name, span, Takes::Value);
                return;
            }
            // Another declaration: its own refusal (elab/never_none.rs), a
            // typing rule.
            _ => return,
        };
        self.record(name, origin, res);
        let new = if name == "t" { "s" } else { "t" };
        let example = match decl {
            "guard let" => format!("guard let {new} = {name} else {{ … }}"),
            _ => format!("if let {new} = {name} {{ … }}"),
        };
        self.report(
            Code::UnwrapNotLocal,
            span,
            &[("name", name), ("what", what), ("example", &example)],
        );
    }

    /// The narrowed name goes on naming the binding it unwraps, so no
    /// shadowing lint sees a new name (part 12 ▸ The sugar table).
    fn rebind_unwrap(&mut self, pattern: &Pattern<'a>) {
        if let PatternKind::Name(Ident { text: name, .. }) = pattern.kind
            && let Some(l) = self.scopes.get(name).copied()
        {
            self.scopes.bind(name, l);
        }
    }
}
