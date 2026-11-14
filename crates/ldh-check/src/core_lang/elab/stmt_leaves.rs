//! The statements that nest no expression's context: the waits, `kill`,
//! `suspend`, a button by its name, and what tells a literal-only value
//! (design part 12 ▸ Positions: `wait n` `Unsigned`, `wait until c`
//! `Bool`, `kill e` `Nothing` and an actor reference), and a local's value
//! with no written type that may not be a ring's `T?`.

use ldh_ir::ast::{
    Callee, Expr as Typed, ExprKind as TKind, Frozen, KillTarget, RingOp, StmtKind as SK,
    Suspended, Type, WaitFor as IrWait,
};

use super::super::stmt::{Block, Pattern, PatternKind, WaitFor};
use super::super::tree::{Expr, ExprKind as CKind, Ident};
use super::stmts::parser;
use super::{Elab, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    /// [`Self::untyped_value`] for a local named `name`, which may not
    /// hold a ring's `T?` unnarrowed either (rulings ▸ Seventy-third round
    /// 7; ring_method.rs ▸ ring_result_held): D-OPTIONAL-RESULT, remedy
    /// `let … else` or a default. A ring of references or of `Dir` gives a
    /// storable optional, which a local holds.
    pub(super) fn untyped_local(&mut self, e: &Expr<'a>, name: &str) -> Result<Typed, Reported> {
        let v = self.untyped_value(e, name)?;
        let ring = matches!(
            &v.kind,
            TKind::Call(c) if matches!(c.callee, Callee::Ring(RingOp::Pop | RingOp::Top))
        );
        if ring && let Some(inner) = super::fit_typed::chained_value(&v.ty) {
            let inner = inner.clone();
            let mut site = Site::named("local", name, v.origin.span);
            site.misuse = format!("stored in {name}");
            let value = self.text(v.origin).to_owned();
            let default = super::report::default_of(&inner);
            let remedy = crate::ring_method::held_remedy(name, &value, default);
            return Err(self.optional_result_with(v.origin, &inner, &site, remedy));
        }
        Ok(v)
    }

    /// The value `e` of a `let` with no written type binding `pattern`
    /// (`name` where it is a name): a local's is [`Self::untyped_local`]'s;
    /// a hidden temporary (desugar/assign.rs ▸ hidden_let) holds what its
    /// one use reads, which judges it there, and `_` binds no local (review
    /// rv64b F4: both were refused as "stored in _").
    pub(super) fn untyped_binding(
        &mut self,
        pattern: &Pattern<'a>,
        e: &Expr<'a>,
        name: &str,
    ) -> Result<Typed, Reported> {
        match &pattern.kind {
            PatternKind::Name(_) => self.untyped_local(e, name),
            PatternKind::Temp(_) | PatternKind::Wildcard => {
                let v = self.synth(e);
                self.typed(v)
            }
            _ => self.untyped_value(e, name),
        }
    }

    #[inline(never)]
    pub(super) fn wait_stmt(
        &mut self,
        at: ldh_ir::ast::Origin,
        w: &WaitFor<'a>,
    ) -> Result<SK, Reported> {
        let w = match w {
            WaitFor::Frames(e) => {
                let e = e.as_ref().ok_or_else(parser)?;
                let stmt = format!("wait {}", self.text(e.origin));
                let count = self.checked(e, Want::Unsigned(Site::wait(&stmt)));
                self.wait_zero_rule(at, e, count.as_ref().ok());
                IrWait::Frames(count?)
            }
            WaitFor::Until(e) => {
                IrWait::Until(self.condition(e.as_ref().ok_or_else(parser)?, "wait until")?)
            }
            WaitFor::Press(b) => IrWait::Press(self.button_named(b.ok_or_else(parser)?)?),
            WaitFor::Release(b) => IrWait::Release(self.button_named(b.ok_or_else(parser)?)?),
        };
        Ok(SK::Wait(w))
    }
    /// A button by its name.
    pub(super) fn button_named(&mut self, b: Ident<'a>) -> Result<ldh_ir::Button, Reported> {
        use ldh_ir::Button as B;
        Ok(match b.text {
            "a" => B::A,
            "b" => B::B,
            "select" => B::Select,
            "start" => B::Start,
            "right" => B::Right,
            "left" => B::Left,
            "up" => B::Up,
            "down" => B::Down,
            _ => {
                let at = self.token_origin(b.span);
                return Err(self.elsewhere(at, "a button name"));
            }
        })
    }
    #[inline(never)]
    pub(super) fn kill_stmt(&mut self, e: Option<&Expr<'a>>) -> Result<SK, Reported> {
        let Some(e) = e else {
            return Ok(SK::Kill(KillTarget::SelfActor));
        };
        let (none, all_none) = self.killed_nones(e);
        if let (Some(why), true) = (none, all_none) {
            return Err(why);
        }
        let v = self.synth(e);
        let v = self.typed(v)?;
        if let Some(why) = none {
            // A `none` value is refused, and the others judged as below.
            if let Type::Optional(_) = v.ty
                && narrowable(&v)
            {
                let _ = self.unchecked_kills(e, &v);
            }
            return Err(why);
        }
        match &v.ty {
            Type::Kind(_) | Type::Protocol(_) => Ok(SK::Kill(KillTarget::Actor(v))),
            // `kill c` with `c: Ball?`: D-OPTIONAL-UNCHECKED until `if let`
            // or `guard let` unwraps it (rulings ▸ Seventy-third round 6,
            // Seventy-sixth round 1), whose binder is a plain reference.
            Type::Optional(r) if matches!(**r, Type::Kind(_) | Type::Protocol(_)) => {
                if narrowable(&v) {
                    return Err(self.kill_values(e, &v));
                }
                Err(self.kill_unnarrowed(&v, r))
            }
            t => Err(self.killed_no_actor(e.origin, t)),
        }
    }

    /// D-TYPE-MISMATCH at `kill e`, `e` (at `at`) of type `t`, no actor:
    /// worded as `kill none` reads (none_operand.rs ▸ killed_nones; 12
    /// Revision 44).
    #[inline(never)]
    fn killed_no_actor(&mut self, at: ldh_ir::ast::Origin, t: &Type) -> Reported {
        // A pool as its parameter is written, not `K[?]`.
        let got = match super::pool_params::pool_member(t) {
            Some(m) => format!("pool {}", self.decls.name(&m)),
            None => self.decls.name(t),
        };
        let expr = self.text(at);
        let (want, place) = crate::none_operand::KILL_WANTS;
        let holes = [
            ("want", want),
            ("place", place),
            ("got", got.as_str()),
            ("expr", expr),
        ];
        let d = self
            .catalog(ldh_diag::Code::TypeMismatch, at, &holes)
            .with_remedy(format!("kill an actor here; {expr} is no actor"));
        self.report(d)
    }

    /// D-OPTIONAL-UNCHECKED at each value `kill e` (typed `v`) may kill
    /// that may be none: an `if`'s values and a `??`'s default, each judged
    /// alone, as optional_stmts.rs ▸ kill_values does; a name or a field
    /// itself. By a loop, not recursion.
    #[inline(never)]
    fn kill_values(&mut self, e: &Expr<'a>, v: &Typed) -> Reported {
        self.unchecked_kills(e, v).unwrap_or_else(|| {
            self.elsewhere(e.origin, "kill of an optional with no optional value")
        })
    }

    /// [`Self::kill_values`]' reports, the first of them.
    fn unchecked_kills(&mut self, e: &Expr<'a>, v: &Typed) -> Option<Reported> {
        let mut first = None;
        let mut todo = vec![(e, v)];
        while let Some((e, v)) = todo.pop() {
            match (&e.kind, &v.kind) {
                (
                    CKind::If(_, a, b),
                    TKind::If {
                        then, otherwise, ..
                    },
                ) => {
                    todo.push((b, otherwise));
                    todo.push((a, then));
                }
                (CKind::Coalesce(_, d), TKind::Coalesce { default, .. }) => todo.push((d, default)),
                // Refused before (killed_nones).
                (CKind::Lit(ldh_syntax::ast::LitKind::None, _), _) => {}
                _ => {
                    if let Type::Optional(r) = &v.ty
                        && !matches!(v.kind, TKind::Convert { .. })
                    {
                        let why = self.unchecked(e, r, super::unchecked::Use::Kill);
                        first.get_or_insert(why);
                    }
                }
            }
        }
        first
    }

    /// D-TYPE-MISMATCH at each `none` kill target `e` may kill, as
    /// none_operand.rs ▸ killed_nones words it (review rv66b F3, F4: the
    /// remedy was `if let b = none { kill b }`): the first report, and
    /// whether `e` may kill nothing but `none`, so it is not typed as well.
    /// By a loop.
    #[inline(never)]
    fn killed_nones(&mut self, e: &Expr<'a>) -> (Option<Reported>, bool) {
        let (mut first, mut others) = (None, false);
        let mut todo = vec![e];
        while let Some(e) = todo.pop() {
            match &e.kind {
                CKind::If(_, a, b) => {
                    todo.push(b);
                    todo.push(a);
                }
                CKind::Coalesce(_, d) => {
                    others = true;
                    todo.push(d);
                }
                CKind::Lit(ldh_syntax::ast::LitKind::None, _) => {
                    let (want, place) = crate::none_operand::KILL_WANTS;
                    let why = self.none_mismatch(
                        e.origin,
                        (want, place.to_owned()),
                        crate::none_operand::NONE_KILLED,
                    );
                    first.get_or_insert(why);
                }
                _ => others = true,
            }
        }
        (first, !others)
    }

    /// D-OPTIONAL-UNCHECKED at `kill v`, `v` of type `ref?` a value no
    /// `let` names (a pool's subscript, a chain, a call; review rv64b F2),
    /// worded as optional_judge.rs words it.
    #[inline(never)]
    fn kill_unnarrowed(&mut self, v: &Typed, r: &Type) -> Reported {
        let shown = self.text(v.origin).trim().to_owned();
        let reason = format!("its type is {}?", self.decls.name(r));
        let initial = match r {
            Type::Kind(_) => self
                .decls
                .name(r)
                .chars()
                .next()
                .map_or("a".into(), |c| c.to_lowercase().to_string()),
            _ => "a".to_owned(),
        };
        let b = self.fresh_at(v.origin, &initial);
        let remedy = crate::optional_judge::kill_remedy(&shown, &b);
        let d = self
            .catalog(
                ldh_diag::Code::OptionalUnchecked,
                v.origin,
                &[("name", &shown), ("reason", &reason)],
            )
            .with_remedy(remedy);
        self.report(d)
    }

    #[inline(never)]
    pub(super) fn suspend_stmt(
        &mut self,
        names: &[Ident<'a>],
        body: &Block<'a>,
    ) -> Result<SK, Reported> {
        let which = if names.is_empty() {
            Suspended::Others
        } else {
            // `suspend walkers, shots { }` names pools or kinds (04 ▸ 5).
            let mut frozen = Vec::new();
            for n in names {
                if let Some(k) = self.decls.kinds.id(n.text) {
                    frozen.push(Frozen::Kind(ldh_ir::ast::KindId(k)));
                } else if let Some((p, _)) = self.decls.pool(n.text) {
                    frozen.push(Frozen::Pool(p));
                } else {
                    let at = self.token_origin(n.span);
                    return Err(self.not_suspendable(n.text, at));
                }
            }
            Suspended::Named(frozen)
        };
        Ok(SK::Suspend {
            which,
            body: self.block(body),
        })
    }
}

/// Whether a kill of `e` is judged as an access through a name is: a name,
/// or a field not reached through a chain (optional_judge.rs ▸ of_kill's
/// `Local` and `Field`), or an `if` or a `??`, whose values are judged each
/// (optional_stmts.rs ▸ kill_values); anything else is [`Elab`]'s
/// `kill_unnarrowed`.
fn narrowable(e: &Typed) -> bool {
    let mut base = match &e.kind {
        TKind::Name(_) | TKind::If { .. } | TKind::Coalesce { .. } => return true,
        TKind::Field { base, .. } => base,
        _ => return false,
    };
    loop {
        base = match &base.kind {
            TKind::OptField { .. } | TKind::OptAlive(_) | TKind::ChainCall(_) => return false,
            TKind::Field { base, .. } | TKind::Index { base, .. } => base,
            _ => return true,
        };
    }
}

/// Whether `e` is made of literals alone, as a literal-only local's value
/// is (03:94).
pub(super) fn literal_only(e: &Expr<'_>) -> bool {
    use super::super::tree::ExprKind as K;
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        match &e.kind {
            K::Lit(..) | K::Folded(_) => {}
            K::Unary(_, x) => stack.push(x),
            K::Binary(_, l, r) => {
                stack.push(l);
                stack.push(r);
            }
            K::If(_, a, b) => {
                stack.push(a);
                stack.push(b);
            }
            // `rand(a, b)` of literals takes its type from its context
            // (04:90), as a literal does.
            K::Call(c) if is_rand(c) => {
                for a in &c.args {
                    match super::call_args::written_value(a) {
                        Some(x) => stack.push(x),
                        None => return false,
                    }
                }
            }
            _ => return false,
        }
    }
    true
}
/// Whether call `c` is `rand`, the built-in or a stream's.
pub(super) fn is_rand(c: &super::super::tree::Call<'_>) -> bool {
    c.callee.is_rand()
}
