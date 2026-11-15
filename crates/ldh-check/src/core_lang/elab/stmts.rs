//! Statements (design part 12 ▸ The core language, Statements; ▸
//! Positions): each core statement elaborated into the typed AST, every
//! expression in it checked under the `want` its row names. A statement
//! whose parts fail still checks the rest, so one fault gives its own
//! diagnostics and no more, and the statement is an Error node in the tree
//! (no Unknown reaches it; part 12 ▸ The typed AST, Revision 65).
//!
//! Statements nest, and `block` → `stmt` → a form's helper recurses once per
//! level, so `stmt`'s arms are each one call to an out-of-line helper
//! (project/gotchas.md: debug builds give every arm's temporaries a slot).

use ldh_ir::ast::{
    Block as IrBlock, Expr as Typed, Mutability, Origin, Place as IrPlace, PlaceBase as IrBase,
    Stmt as IrStmt, StmtKind as SK, TestStmt, Type, WaitFor as IrWait,
};
use ldh_syntax::ast::TypeRef;

use super::super::stmt::{Block, Pattern, PatternKind, Stmt, StmtKind};
use super::super::tree::{Expr, ExprKind, Ident, Place};
use super::place::Access;
use super::work::Upstream;
use super::{Elab, Reported, Site, Val, Want};

/// Upstream's token: a part the source does not complete.
pub(super) fn parser() -> Reported {
    Reported::upstream(Upstream::Parser)
}

/// Upstream's token: a written type refused where it is written (the
/// resolver's D-UNKNOWN-NAME, or decl_types.rs), read again.
pub(super) fn refused_type() -> Reported {
    Reported::upstream(Upstream::Resolver)
}

impl<'a> Elab<'a, '_> {
    /// A block: each statement in order, a failed one an Error node, the
    /// names narrowed in it, and the early exits noted in it
    /// (unchecked.rs), dropped at its end.
    pub(crate) fn block(&mut self, b: &Block<'a>) -> IrBlock {
        let marks = (self.frame.narrowed.len(), self.frame.exits.len());
        let mut out = Vec::with_capacity(b.stmts.len());
        for (i, s) in b.stmts.iter().enumerate() {
            self.temp_want = self.temp_want(s, b.stmts.get(i + 1));
            if let Err(why) = self.stmt(s, &mut out) {
                let e = self.error_stmt(s.origin, why);
                out.push(e);
            }
        }
        self.unnarrow(marks.0);
        self.frame.exits.truncate(marks.1);
        out
    }

    pub(super) fn opt_block(&mut self, b: Option<&Block<'a>>) -> Option<IrBlock> {
        b.map(|b| self.block(b))
    }

    /// One statement. Its arms hold only a boxed kind each, so its frame
    /// stays small on the nesting recursion: a statement that nests blocks
    /// goes through a boxing wrapper of its own, and every other through
    /// [`Self::leaf`], which returns before anything nests.
    #[inline(never)]
    fn stmt(&mut self, s: &Stmt<'a>, out: &mut IrBlock) -> Result<(), Reported> {
        let at = s.origin;
        let kind = match &s.kind {
            StmtKind::If {
                branches,
                else_block,
            } => self.if_stmt(at, branches, else_block.as_ref()),
            StmtKind::Guard {
                clauses,
                else_block,
            } => self.boxed_guard(clauses, else_block.as_ref()),
            StmtKind::Match { scrutinee, arms } => self.boxed_match(at, scrutinee.as_ref(), arms),
            StmtKind::While { cond, max, body } => self.while_stmt(cond, max.as_ref(), body),
            StmtKind::Repeat { count, body } => self.repeat_stmt(count.as_ref(), body),
            StmtKind::For {
                pattern,
                iterable,
                body,
            } => self.for_stmt(at, pattern.as_ref(), iterable.as_ref(), body),
            StmtKind::Race {
                par,
                blocks,
                finally,
            } => self.boxed_race(*par, blocks, finally.as_ref()),
            StmtKind::Spawn { spawn, else_block } => {
                self.boxed_spawn(at, spawn, else_block.as_ref())
            }
            StmtKind::Suspend { names, body } => self.boxed_suspend(names, body),
            StmtKind::AllowTear(b) => self.boxed_allow(b),
            StmtKind::Form {
                node,
                operands,
                blocks,
            } => self.boxed_form(*node, operands, blocks),
            _ => self.leaf(s),
        }?;
        out.push(IrStmt {
            origin: at,
            kind: *kind,
        });
        Ok(())
    }

    /// A statement that nests no block.
    #[inline(never)]
    fn leaf(&mut self, s: &Stmt<'a>) -> Result<Box<SK>, Reported> {
        let at = s.origin;
        self.let_rules(s);
        let kind = match &s.kind {
            StmtKind::Let {
                mutable,
                pattern,
                ty,
                value,
            } => self.let_stmt(at, *mutable, pattern, *ty, value.as_ref()),
            StmtKind::Destructure { binders, values } => self.destructure(binders, values),
            StmtKind::Assign { place, value } => self.assign(at, place, value),
            StmtKind::Call(c) => self.call_stmt(c),
            StmtKind::Break => Ok(SK::Break),
            StmtKind::Continue => Ok(SK::Continue),
            StmtKind::Return(e) => self.return_stmt(at, e.as_ref()),
            StmtKind::Wait(w) => self.wait_stmt(at, w),
            StmtKind::Yield => Ok(SK::Wait(IrWait::Yield)),
            StmtKind::Await(w) => self.await_wait(w).map(SK::Await),
            StmtKind::Emit { event, args } => self.emit_stmt(at, *event, args),
            StmtKind::Kill(e) => self.kill_stmt(e.as_ref()),
            StmtKind::Set { place, value } => self.set_stmt(at, place, value.as_ref()),
            _ => Err(self.defect(at, "a nesting statement taken as a leaf".to_owned())),
        }?;
        Ok(Box::new(kind))
    }

    #[inline(never)]
    fn boxed_guard(
        &mut self,
        c: &[super::super::stmt::Clause<'a>],
        e: Option<&Block<'a>>,
    ) -> Result<Box<SK>, Reported> {
        self.guard_stmt(c, e).map(Box::new)
    }

    #[inline(never)]
    fn boxed_match(
        &mut self,
        at: Origin,
        s: Option<&Expr<'a>>,
        arms: &[super::super::stmt::Arm<'a>],
    ) -> Result<Box<SK>, Reported> {
        self.match_stmt(at, s, arms).map(Box::new)
    }

    #[inline(never)]
    fn boxed_race(
        &mut self,
        par: bool,
        b: &[Block<'a>],
        f: Option<&Block<'a>>,
    ) -> Result<Box<SK>, Reported> {
        self.race_stmt(par, b, f).map(Box::new)
    }

    #[inline(never)]
    fn boxed_spawn(
        &mut self,
        at: ldh_ir::ast::Origin,
        s: &super::super::tree::Spawn<'a>,
        e: Option<&Block<'a>>,
    ) -> Result<Box<SK>, Reported> {
        self.spawn_stmt(at, s, e).map(Box::new)
    }

    #[inline(never)]
    fn boxed_suspend(&mut self, n: &[Ident<'a>], b: &Block<'a>) -> Result<Box<SK>, Reported> {
        self.suspend_stmt(n, b).map(Box::new)
    }

    #[inline(never)]
    fn boxed_allow(&mut self, b: &Block<'a>) -> Result<Box<SK>, Reported> {
        Ok(Box::new(SK::AllowTear(self.block(b))))
    }

    #[inline(never)]
    fn boxed_form(
        &mut self,
        n: ldh_syntax::ast::Node<'a>,
        o: &[Expr<'a>],
        b: &[Block<'a>],
    ) -> Result<Box<SK>, Reported> {
        self.form_stmt(n, o, b).map(Box::new)
    }

    /// `v` as a typed-AST expression, or the token of the error it stands
    /// after. A literal no context typed is given its default first.
    pub(super) fn typed(&mut self, v: Val) -> Result<Typed, Reported> {
        match self.settle(v) {
            Val::Typed(e) => Ok(e),
            Val::Unknown { why, .. } => Err(why),
            v => Err(self.defect(v.origin(), "a value left untyped".to_owned())),
        }
    }

    /// `e` checked under `want`.
    pub(super) fn checked(&mut self, e: &Expr<'a>, want: Want) -> Result<Typed, Reported> {
        let v = self.check(e, &want);
        self.typed(v)
    }

    /// A condition of `of` (`if`, `while`, …): `Bool`.
    pub(super) fn condition(&mut self, e: &Expr<'a>, of: &str) -> Result<Typed, Reported> {
        self.checked(e, Want::Bool(Site::condition(of)))
    }

    /// A value with no expected type, named `name` where it is stored: a
    /// chain's optional value is refused, since only a chain may carry
    /// one (D-OPTIONAL-RESULT, chain_misuse.rs ▸ stored_untyped), and so is
    /// an `if` whose value is one or a ring's `T?` (review rv64b F3).
    pub(super) fn untyped_value(&mut self, e: &Expr<'a>, name: &str) -> Result<Typed, Reported> {
        if Self::is_no_value_form(e) {
            return Err(self.no_value_local(e, name));
        }
        let v = self.synth(e);
        let v = self.typed(v)?;
        if (self.stored_chain(e) || matches!(e.kind, ExprKind::If(..)))
            && let Some(inner) = super::fit_typed::chained_value(&v.ty)
        {
            let inner = inner.clone();
            let mut site = Site::named("local", name, v.origin.span);
            site.misuse = format!("stored in {name}");
            return Err(self.optional_result(v.origin, &inner, &site));
        }
        Ok(v)
    }

    #[inline(never)]
    fn let_stmt(
        &mut self,
        at: Origin,
        mutable: bool,
        pattern: &Pattern<'a>,
        ty: Option<TypeRef<'a>>,
        value: Option<&Expr<'a>>,
    ) -> Result<SK, Reported> {
        let value_expr = value;
        let mutability = if mutable {
            Mutability::Var
        } else {
            Mutability::Let
        };
        let name = match &pattern.kind {
            PatternKind::Name(id) => id.text,
            _ => "_",
        };
        let mut written = None;
        let value = match (ty, value) {
            (Some(t), Some(v)) => match self.written_type(t, pattern.origin) {
                Ok(t) => {
                    written = Some(t.clone());
                    self.checked(v, Want::Exactly(t, Site::named("local", name, at.span)))
                }
                Err(why) => {
                    if !self.constructs_failed_type(v, t.syntax().text()) {
                        let _ = self.against_error(v);
                    }
                    Err(why)
                }
            },
            (None, Some(v)) if self.temp_want_of(pattern).is_some() => {
                let want = self.temp_want_of(pattern).expect("a temporary's want");
                self.checked(v, want)
            }
            (None, Some(v)) if let Some(why) = self.miscounted(pattern, v) => Err(why),
            (None, Some(v)) => match self.literal_local_type(pattern, v, mutable) {
                Some(t) => self.checked(v, Want::Exactly(t, Site::named("local", name, at.span))),
                None => self.untyped_let(pattern, v, name, mutable),
            },
            (_, None) => Err(self.defect(at, "a local with no value".to_owned())),
        };
        // A written type is the binding's whatever its value.
        let matched = written
            .clone()
            .or_else(|| value.as_ref().ok().map(|v| v.ty.clone()));
        self.let_pattern_rules(pattern, matched.as_ref());
        let value =
            value.inspect_err(|_| self.refused_binders(pattern, written.clone(), mutability))?;
        if written.is_none()
            && let Some(why) = self.no_vector_destructured(pattern, &value.ty)
        {
            self.refused_binders(pattern, None, mutability);
            return Err(why);
        }
        if let Some(why) = self.pool_local(pattern, name, &value.ty) {
            self.refused_binders(pattern, None, mutability);
            return Err(why);
        }
        // A written type is the binding's, though the value fits it as
        // another (a `Ball` in `let c: Actor = b`).
        let ty = written.clone().unwrap_or_else(|| value.ty.clone());
        let binder = self.bind_one(pattern, ty, mutability)?;
        if let (PatternKind::Name(id), Some(v)) = (&pattern.kind, value_expr) {
            self.note_spawned(*id, v);
        }
        Ok(SK::Let { binder, value })
    }

    /// The one binder of a `let`, `var`, destructuring component or loop.
    pub(super) fn bind_one(
        &mut self,
        p: &Pattern<'a>,
        ty: Type,
        mutability: Mutability,
    ) -> Result<ldh_ir::ast::Binder, Reported> {
        match &p.kind {
            PatternKind::Name(id) => self.declare_named(*id, ty, mutability, p.origin),
            PatternKind::Temp(t) => self.declare_temp(*t, ty, p.origin),
            PatternKind::Wildcard => {
                let s = self.fresh_slot();
                Ok(self.declare(s, None, ty, mutability, p.origin))
            }
            // `let (a, b) = m` of another type (a vector of two is the
            // desugarer's, desugar/binding.rs ▸ vector_destructure).
            PatternKind::Tuple(subs) => {
                Err(self.tuple_pattern_mismatch(&ty, subs.len(), (p.origin, "let")))
            }
            _ => Err(self.elsewhere(p.origin, "a pattern where one name binds")),
        }
    }

    #[inline(never)]
    fn destructure(
        &mut self,
        binders: &[Pattern<'a>],
        values: &[Expr<'a>],
    ) -> Result<SK, Reported> {
        let mut typed = Vec::new();
        let mut failed = None;
        for (v, p) in values.iter().zip(binders) {
            let value = match &p.kind {
                PatternKind::Name(id) => self.untyped_local(v, id.text),
                _ => self.untyped_value(v, "_"),
            };
            self.let_pattern_rules(p, value.as_ref().ok().map(|e| &e.ty));
            match value {
                Ok(e) => typed.push(e),
                Err(why) => failed = Some(why),
            }
        }
        for p in binders.iter().skip(values.len()) {
            self.let_pattern_rules(p, None);
        }
        if let Some(why) = failed {
            for p in binders {
                self.poison_binders(p);
            }
            return Err(why);
        }
        if let Some(why) = self.pool_components(binders, &typed) {
            for p in binders {
                self.poison_binders(p);
            }
            return Err(why);
        }
        let mut bindings = Vec::new();
        for (p, e) in binders.iter().zip(typed) {
            let b = self.bind_one(p, e.ty.clone(), Mutability::Let)?;
            bindings.push((b, e));
        }
        Ok(SK::Destructure { bindings })
    }

    #[inline(never)]
    fn assign(&mut self, at: Origin, place: &Place<'a>, value: &Expr<'a>) -> Result<SK, Reported> {
        let p = match self.place(place, Access::Write) {
            Ok(p) => p,
            Err(why) => {
                self.refused_write_value(at, place, value);
                return Err(why);
            }
        };
        let site = Site::named(place_kind(&p), self.text(place.origin), at.span);
        // A value written to a literal-only local that its type does not
        // hold names its declaration in the remedy (infer_locals.rs).
        let mark = self.begin_local_write(place, value);
        let value = self.checked(value, Want::Exactly(p.ty.clone(), site));
        self.end_local_write(mark);
        Ok(SK::Assign {
            place: p,
            value: value?,
        })
    }

    /// The value of a write its place refused: where the place still types
    /// as a read (a `let`, a read-only parameter), the value meets that
    /// type, a mistake of its own (`i = 7` past `foes.Index`); else it is
    /// judged alone.
    #[inline(never)]
    fn refused_write_value(&mut self, at: Origin, place: &Place<'a>, value: &Expr<'a>) {
        let quiet = std::mem::replace(&mut self.quiet, true);
        let read = self.place(place, Access::Read);
        self.quiet = quiet;
        match read {
            Ok(p) => {
                let site = Site::named(place_kind(&p), self.text(place.origin), at.span);
                // An unwrapped name's write meant the optional binding, so
                // its value meets that: one report (review rv67a F7).
                let ty = self.unwrapped_binding_type(place).unwrap_or(p.ty);
                let _ = self.checked(value, Want::Exactly(ty, site));
            }
            // `x op= e` is `x = x op e`: the read of `x` is a copy of the
            // place the write just refused, so it is not read again, or the
            // place's error is reported again, worded as the copy's
            // (leaf `ikye36`); `e` meets the operator beside it as beside
            // poison, refused where no partner makes it right (review
            // rv77b F2).
            Err(why) => match &value.kind {
                ExprKind::Binary(op, lhs, rhs)
                    if super::compound_report::is_compound(value.origin) =>
                {
                    let at = self.at(value, *op, lhs, rhs);
                    let r = self.synth(rhs);
                    let _ = self.operands(&at, Val::unknown(lhs.origin, why), r);
                }
                _ => self.judged_alone(value),
            },
        }
    }

    /// A test's `set place = e`: the place typed as a write with no write
    /// rule, the value `Exactly` its type (test_set.rs words it a field).
    #[inline(never)]
    fn set_stmt(
        &mut self,
        at: Origin,
        place: &Place<'a>,
        value: Option<&Expr<'a>>,
    ) -> Result<SK, Reported> {
        let value = value.ok_or_else(parser)?;
        let p = match self.place(place, Access::Set) {
            Ok(p) => p,
            Err(why) => {
                self.judged_alone(value);
                return Err(why);
            }
        };
        let site = Site::named("field", self.text(place.origin), at.span);
        let value = self.checked(value, Want::Exactly(p.ty.clone(), site))?;
        Ok(SK::Test(TestStmt::Set { place: p, value }))
    }

    /// A value whose place failed (a write's place, an `emit` of another
    /// count): still judged for its own errors (review rv49 F2, F3), but
    /// where only its place could type it (a tuple, a `.member`, `rand(a,
    /// b)` of literals) without the D-ANNOTATION-NEEDED that would add to
    /// the place's one report (review rv48 F4): a tuple's components are
    /// judged one by one.
    #[inline(never)]
    pub(super) fn judged_alone(&mut self, value: &Expr<'a>) {
        use super::super::tree::{Callee, ExprKind};
        // A variant built with a payload, `.Move(by: w + x)`: only the place
        // types the variant, so its payload is judged alone (review rv50
        // F6).
        if let ExprKind::Call(c) = &value.kind
            && let Callee::Expr(f) = &c.callee
            && matches!(f.kind, ExprKind::Member(_))
        {
            for a in c.args.iter().chain(&c.unbound) {
                if let Some(v) = super::call_args::written_value(a) {
                    self.judged_alone(v);
                }
            }
            return;
        }
        if !super::operands::needs_context(value) {
            let _ = self.synth(value);
            return;
        }
        match &value.kind {
            ExprKind::Tuple(items) => {
                for i in items {
                    self.judged_alone(i);
                }
            }
            ExprKind::Call(c) => self.rand_alone(c),
            _ => {}
        }
    }

    #[inline(never)]
    fn call_stmt(&mut self, c: &super::super::tree::Call<'a>) -> Result<SK, Reported> {
        let v = self.call(c, &Want::Nothing);
        let e = self.typed(v)?;
        match e.kind {
            ldh_ir::ast::ExprKind::Call(call) => self.call_statement(call, c.origin),
            // A call whose argument was refused (calls.rs ▸ declared_call).
            ldh_ir::ast::ExprKind::Error => Err(Reported::issued()),
            _ => Err(self.defect(c.origin, "a call statement that is no call".to_owned())),
        }
    }

    #[inline(never)]
    fn return_stmt(&mut self, at: Origin, e: Option<&Expr<'a>>) -> Result<SK, Reported> {
        let Some(e) = e else {
            return Ok(SK::Return(None));
        };
        match self.frame.returns.clone() {
            Some(t) if t != Type::Unit => {
                let site = Site::returned(&self.frame.callable.clone());
                Ok(SK::Return(Some(self.checked(e, Want::Exactly(t, site))?)))
            }
            _ => Err(self.returned_from_no_result(e, at)),
        }
    }

    #[inline(never)]
    fn race_stmt(
        &mut self,
        par: bool,
        blocks: &[Block<'a>],
        finally: Option<&Block<'a>>,
    ) -> Result<SK, Reported> {
        let branches = blocks.iter().map(|b| self.block(b)).collect();
        let finally = self.opt_block(finally);
        Ok(if par {
            SK::Par { branches, finally }
        } else {
            SK::Race { branches, finally }
        })
    }
}

/// What a place is, as D-NARROWING and D-TYPE-MISMATCH name it (write.rs
/// ▸ place_kind): a `local`, a program-wide `var`, or a `field`.
pub(super) fn place_kind(p: &IrPlace) -> &'static str {
    use ldh_ir::ast::Name;
    match (&p.base, p.segs.is_empty()) {
        (IrBase::Name(Name::Local(_) | Name::Param(_)), true) => "local",
        (IrBase::Name(Name::Global(_)), true) => "var",
        _ => "field",
    }
}
