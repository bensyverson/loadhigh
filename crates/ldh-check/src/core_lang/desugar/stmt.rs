//! Blocks and statements. A statement may become several (a hidden `let`
//! before the rewrite that reads it), so each is desugared into the
//! enclosing block's list.

use ldh_ir::ast::{Hidden, Span, Sugar};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{
    Block as SBlock, Clause as SClause, Expr as SExpr, IfLetStmt, IfStmt, MatchStmt, Node,
    Stmt as SStmt, StmtKind as SKind,
};

use super::Desugarer;
use crate::core_lang::stmt::{
    Arm, ArmBody, Block, Branch, Clause, Pattern, PatternKind, Stmt, StmtKind, WaitFor,
};
use crate::core_lang::tree::{Arg, Expr, ExprKind, Ident};

impl<'a> Desugarer<'a, '_> {
    /// A block in a scope of its own.
    pub fn block(&mut self, b: Option<SBlock<'a>>, parent: Node<'a>) -> Block<'a> {
        let node = b.map_or(parent, |b| b.0);
        self.scopes.push();
        let mut stmts = Vec::new();
        if let Some(b) = b {
            for s in b.stmts() {
                self.stmt(s, &mut stmts);
            }
        }
        self.scopes.pop();
        Block {
            stmts,
            origin: self.at(node),
        }
    }

    /// `stmts`, in the current scope (an owner's script, a test's body).
    pub fn script(&mut self, stmts: Vec<SStmt<'a>>, node: Node<'a>) -> Block<'a> {
        let mut out = Vec::new();
        for s in stmts {
            self.stmt(s, &mut out);
        }
        Block {
            stmts: out,
            origin: self.at(node),
        }
    }

    /// One statement into `out`. It recurses once per nesting level
    /// (through a block), so its arms each hold only a boxed kind: debug
    /// builds give every arm's temporaries a slot of their own, and the
    /// elaborator's pipeline runs under `check`'s walk budget
    /// (tests/it/depth.rs; project/gotchas.md).
    #[inline(never)]
    pub fn stmt(&mut self, s: SStmt<'a>, out: &mut Vec<Stmt<'a>>) {
        let n = s.syntax();
        let kind: Box<StmtKind<'a>> = match s {
            SStmt::Let(l) => return self.let_stmt(l, out),
            SStmt::Assign(a) => return self.assign(a, out),
            SStmt::Call(c) if c.callee().is_some_and(|p| p.is_chained()) => {
                return self.chained_call_stmt(n, c, out);
            }
            SStmt::Other(SKind::Test, n) => return self.test_stmt(n, out),
            s => self.nested_kind(n, s),
        };
        let origin = match *kind {
            StmtKind::While { .. } if n.kind() == NodeKind::LoopStmt => {
                self.at(n).with_sugar(Sugar::Loop)
            }
            _ => self.at(n),
        };
        out.push(Stmt {
            kind: *kind,
            origin,
        });
    }

    #[inline(never)]
    fn chained_call_stmt(
        &mut self,
        n: Node<'a>,
        c: ldh_syntax::ast::CallStmt<'a>,
        out: &mut Vec<Stmt<'a>>,
    ) {
        if let Some(p) = c.callee() {
            self.chain_call(n, p, &c.args().collect::<Vec<_>>(), out);
        }
    }

    /// A statement that becomes one Core statement, boxed.
    #[inline(never)]
    fn nested_kind(&mut self, n: Node<'a>, s: SStmt<'a>) -> Box<StmtKind<'a>> {
        match s {
            SStmt::If(i) => self.boxed_kind(|d| d.if_stmt(i)),
            SStmt::IfLet(i) => self.boxed_kind(|d| d.if_let(i)),
            SStmt::Match(m) => self.boxed_kind(|d| d.match_stmt(m)),
            SStmt::Other(k, n) => self.boxed_kind(|d| d.other_stmt(k, n)),
            s => self.boxed_kind(|d| d.plain_kind(n, s)),
        }
    }

    /// `f`'s statement, boxed, built in a frame of its own.
    #[inline(never)]
    fn boxed_kind(&mut self, f: impl FnOnce(&mut Self) -> StmtKind<'a>) -> Box<StmtKind<'a>> {
        Box::new(f(self))
    }

    fn plain_kind(&mut self, n: Node<'a>, s: SStmt<'a>) -> StmtKind<'a> {
        match s {
            SStmt::Var(v) => self.var_stmt(v),
            SStmt::Call(c) => match c.callee() {
                Some(p) => StmtKind::Call(self.place_call(n, p, &c.args().collect::<Vec<_>>())),
                None => self.form(n),
            },
            SStmt::Guard(g) => {
                // The clauses see each other's binders and the `else` sees
                // none; then the binders escape into the rest of the block
                // (conditions.rs ▸ guard_stmt).
                self.scopes.push();
                let clauses = self.clauses(g.clauses());
                self.scopes.pop();
                let else_block = g.else_block().map(|b| self.block(Some(b), n));
                for c in &clauses {
                    if let Clause::Let { pattern, .. } = c {
                        self.bind_pattern(pattern);
                    }
                }
                StmtKind::Guard {
                    clauses,
                    else_block,
                }
            }
            SStmt::For(f) => {
                let iterable = f.iterable().map(|e| self.expr(e));
                self.scopes.push();
                let pattern = f.pattern().map(|p| self.pattern(p));
                if let Some(p) = &pattern {
                    self.bind_pattern(p);
                }
                let body = self.block(f.body(), n);
                self.scopes.pop();
                StmtKind::For {
                    pattern,
                    iterable,
                    body,
                }
            }
            SStmt::Spawn(sp) => {
                let args: Vec<_> = sp.args().collect();
                let spawn = self.spawn(n, sp.kind_name(), &args, sp.pool());
                let else_block = sp.else_block().map(|b| self.block(Some(b), n));
                StmtKind::Spawn { spawn, else_block }
            }
            _ => self.form(n),
        }
    }

    fn var_stmt(&mut self, v: ldh_syntax::ast::VarStmt<'a>) -> StmtKind<'a> {
        let value = v.value().map(|e| self.expr(e));
        let origin = self.at(v.0);
        let pattern = Pattern {
            kind: match v.name() {
                Some(name) => {
                    self.scopes.bind(name.text, ());
                    PatternKind::Name(Ident::of(name))
                }
                None => PatternKind::Wildcard,
            },
            origin,
        };
        StmtKind::Let {
            mutable: true,
            pattern,
            ty: v.ty(),
            value,
        }
    }

    #[inline(never)]
    fn if_stmt(&mut self, i: IfStmt<'a>) -> StmtKind<'a> {
        let mut branches = Vec::new();
        let mut else_block = None;
        for b in i.if_branches() {
            if b.clauses.is_empty() && else_block.is_none() && !branches.is_empty() {
                else_block = Some(self.block(Some(b.block), i.0));
                continue;
            }
            self.scopes.push();
            let clauses = self.clauses(b.clauses);
            let block = self.block(Some(b.block), i.0);
            self.scopes.pop();
            branches.push(Branch { clauses, block });
        }
        StmtKind::If {
            branches,
            else_block,
        }
    }

    fn if_let(&mut self, i: IfLetStmt<'a>) -> StmtKind<'a> {
        self.scopes.push();
        let clauses = self.clauses(i.clauses());
        let block = self.block(i.then_block(), i.0);
        self.scopes.pop();
        let else_block = i.else_block().map(|b| self.block(Some(b), i.0));
        StmtKind::If {
            branches: vec![Branch { clauses, block }],
            else_block,
        }
    }

    /// A condition's clauses, each binder bound in the current scope as it
    /// is met, so a later clause sees it.
    fn clauses(&mut self, cs: Vec<SClause<'a>>) -> Vec<Clause<'a>> {
        cs.into_iter()
            .map(|c| match c {
                SClause::Test(e) => Clause::Test(self.expr(e)),
                SClause::Bind(lc) => {
                    let value = lc.value().map(|e| self.expr(e));
                    let pattern = match lc.pattern() {
                        Some(p) => self.pattern(p),
                        None => self.wildcard(lc.0),
                    };
                    self.bind_pattern(&pattern);
                    Clause::Let {
                        pattern,
                        value,
                        unwrap_in_place: false,
                        origin: self.at(lc.0),
                    }
                }
                SClause::Unwrap(u) => {
                    let made = self
                        .hidden(u.0, Hidden::Copy)
                        .with_sugar(Sugar::UnwrapInPlace);
                    let name = u.name();
                    let value = name.map_or(ExprKind::Missing, |n| ExprKind::Name(n.text));
                    let kind =
                        name.map_or(PatternKind::Wildcard, |n| PatternKind::Name(Ident::of(n)));
                    if let Some(n) = name {
                        self.scopes.bind(n.text, ());
                    }
                    Clause::Let {
                        pattern: Pattern { kind, origin: made },
                        value: Some(Expr::new(value, made)),
                        unwrap_in_place: true,
                        origin: self.at(u.0).with_sugar(Sugar::UnwrapInPlace),
                    }
                }
            })
            .collect()
    }

    #[inline(never)]
    fn match_stmt(&mut self, m: MatchStmt<'a>) -> StmtKind<'a> {
        let scrutinee = m.scrutinee().map(|e| self.expr(e));
        let arms = m
            .arms()
            .map(|a| {
                self.scopes.push();
                let pattern = a.pattern().map(|p| self.pattern(p));
                if let Some(p) = &pattern {
                    self.bind_pattern(p);
                }
                let exprs: Vec<SExpr<'a>> = a.exprs().collect();
                let block = a.block();
                // The guard comes first; an arm with no block ends in its value.
                let guarded = exprs.len() > usize::from(block.is_none());
                let guard = exprs.first().filter(|_| guarded).map(|g| self.expr(*g));
                let body = match block {
                    Some(b) => ArmBody::Block(self.block(Some(b), a.0)),
                    None => match exprs.last().filter(|_| !exprs.is_empty()) {
                        Some(v) => ArmBody::Value(self.expr(*v)),
                        None => ArmBody::Missing,
                    },
                };
                self.scopes.pop();
                Arm {
                    pattern,
                    guard,
                    body,
                    origin: self.at(a.0),
                }
            })
            .collect();
        StmtKind::Match { scrutinee, arms }
    }

    /// The statements read through their child expressions and blocks.
    #[inline(never)]
    fn other_stmt(&mut self, k: SKind, n: Node<'a>) -> StmtKind<'a> {
        let first = |d: &mut Self| ldh_syntax::ast::exprs_of(n).next().map(|e| d.expr(e));
        let blocks = |d: &mut Self| -> Vec<Block<'a>> {
            n.children()
                .filter_map(SBlock::cast)
                .map(|b| d.block(Some(b), n))
                .collect()
        };
        match k {
            SKind::While => {
                let mut es = ldh_syntax::ast::exprs_of(n);
                let cond = self.opt_expr(es.next(), n);
                let max = es.next().map(|e| self.expr(e));
                let body = self.block(n.children().find_map(SBlock::cast), n);
                StmtKind::While { cond, max, body }
            }
            SKind::Loop => {
                let (start, _) = n.range();
                let keyword = Span {
                    start: start as u32,
                    end: (start + "loop".len()) as u32,
                };
                let origin = ldh_ir::ast::Origin {
                    span: keyword,
                    ..self.hidden(n, Hidden::Implied)
                }
                .with_sugar(Sugar::Loop);
                let cond = Expr::new(
                    ExprKind::Lit(ldh_syntax::ast::LitKind::True, "true"),
                    origin,
                );
                let body = self.block(n.children().find_map(SBlock::cast), n);
                StmtKind::While {
                    cond,
                    max: None,
                    body,
                }
            }
            SKind::Repeat => StmtKind::Repeat {
                count: first(self),
                body: self.block(n.children().find_map(SBlock::cast), n),
            },
            SKind::Break => StmtKind::Break,
            SKind::Continue => StmtKind::Continue,
            SKind::Return => StmtKind::Return(first(self)),
            SKind::Yield => StmtKind::Yield,
            SKind::Kill => StmtKind::Kill(first(self)),
            SKind::Wait => StmtKind::Wait(self.wait_for(n)),
            SKind::Await => match n.child(NodeKind::WaitExpr) {
                Some(w) => StmtKind::Await(self.wait(w)),
                None => self.form(n),
            },
            SKind::Race | SKind::Par => {
                let mut blocks = blocks(self);
                let finally = if n.has_word("finally") {
                    blocks.pop()
                } else {
                    None
                };
                StmtKind::Race {
                    par: k == SKind::Par,
                    blocks,
                    finally,
                }
            }
            SKind::Emit => {
                let args = super::args_of(n)
                    .into_iter()
                    .map(|a| Arg::Written {
                        label: a.label().map(Ident::of),
                        value: Box::new(Arg::Value(self.opt_expr(a.value(), a.0))),
                    })
                    .collect();
                StmtKind::Emit {
                    event: n.words().nth(1).map(Ident::of),
                    args,
                }
            }
            SKind::Suspend => {
                let names = n
                    .words()
                    .skip(1)
                    .filter(|w| w.text != "others")
                    .map(Ident::of)
                    .collect();
                let body = self.block(n.children().find_map(SBlock::cast), n);
                StmtKind::Suspend { names, body }
            }
            SKind::Allow => StmtKind::AllowTear(self.block(n.children().find_map(SBlock::cast), n)),
            _ => self.form(n),
        }
    }

    /// A test statement: `set place = e` as a place and a value (through a
    /// chain, the `if let` of a chain write), the rest as forms.
    fn test_stmt(&mut self, n: Node<'a>, out: &mut Vec<Stmt<'a>>) {
        let place = n.child(NodeKind::Place).map(ldh_syntax::ast::Place);
        let kind = match place {
            Some(p) if n.words().next().is_some_and(|w| w.text == "set") => {
                let value = n.children().find_map(SExpr::cast);
                if p.is_chained() {
                    return self.chain_set(n, p, value, out);
                }
                StmtKind::Set {
                    place: self.place(p),
                    value: value.map(|e| self.expr(e)),
                }
            }
            _ => self.form(n),
        };
        out.push(Stmt {
            kind,
            origin: self.at(n),
        });
    }

    /// `wait n`, `wait until c`, `wait press b`, `wait release b`.
    fn wait_for(&mut self, n: Node<'a>) -> WaitFor<'a> {
        let first = ldh_syntax::ast::exprs_of(n).next();
        let button = || n.words().last().map(Ident::of);
        if n.has_word("until") {
            WaitFor::Until(first.map(|e| self.expr(e)))
        } else if n.has_word("press") {
            WaitFor::Press(button())
        } else if n.has_word("release") {
            WaitFor::Release(button())
        } else {
            WaitFor::Frames(first.map(|e| self.expr(e)))
        }
    }

    /// A statement no sugar row touches: its operands and blocks desugared.
    pub fn form(&mut self, n: Node<'a>) -> StmtKind<'a> {
        let operands = self.operands(n);
        let blocks = n
            .children()
            .filter_map(SBlock::cast)
            .map(|b| self.block(Some(b), n))
            .collect();
        StmtKind::Form {
            node: n,
            operands,
            blocks,
        }
    }
}
