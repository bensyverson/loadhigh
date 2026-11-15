//! The statements Pong brings beyond the order programs (leaf rFk4FV): a
//! whole `pos` assigned, a spawn with an `else` or a `guard let`, `play`
//! (K11), and a `proc` call, inlined.

use ldh_ir::ast::{self, Callee, Clause, ExprKind, Name, Origin, PatternKind, StmtKind};
use ldh_ir::lir::{Cond, Op, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::statics::visit;

impl Lower<'_> {
    /// `place = value`; a whole `pos` takes a `v2`'s two parts, both read
    /// before either is stored.
    pub(crate) fn assign(
        &mut self,
        o: &Origin,
        place: &ast::Place,
        value: &ast::Expr,
    ) -> Result<(), LowerError> {
        if let (ast::PlaceBase::ActorField { actor, field }, true) =
            (&place.base, place.segs.is_empty())
            && let ExprKind::Vector { x, y } = &value.kind
        {
            let parts = self.actor_field(actor, *field)?;
            if let [px, py] = parts.as_slice() {
                let vx = self.expr(x)?;
                let vy = self.expr(y)?;
                for (dst, src) in [(px.clone(), vx), (py.clone(), vy)] {
                    self.op(o, Op::Copy { dst, src });
                }
                return Ok(());
            }
        }
        let dst = self.place(place)?;
        self.expr_into(value, dst)
    }

    /// A spawn that runs `otherwise` when it finds no slot (K3's `HL` = 0).
    pub(crate) fn spawn_else(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let ok = self.temp(&ast::Type::Scalar(Scalar::U8), o)?;
        self.spawn(o, spawn, Some(ok.clone()))?;
        let (made, full) = (self.new_block(o), self.new_block(o));
        self.finish(
            o,
            Term::If {
                cond: Cond::Truthy(ok),
                then: made,
                otherwise: full,
            },
        );
        self.enter(full);
        self.block(otherwise)?;
        if self.is_open() {
            self.finish(o, Term::Goto(made));
        }
        self.enter(made);
        Ok(())
    }

    /// `guard let r = spawn K(…) else { … }`, `K` a single kind no `kill`
    /// in the program can end: `r` then always names `K`'s one slot, so its
    /// fields are that slot's (K7) and it needs no storage or generation
    /// check (K5).
    pub(crate) fn guard(
        &mut self,
        o: &Origin,
        clauses: &[Clause],
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let [Clause::Let { pattern, value }] = clauses else {
            return Err(self.unsupported("this `guard`", o));
        };
        let (PatternKind::Bind(b), ExprKind::Spawn(spawn)) = (&pattern.kind, &value.kind) else {
            return Err(self.unsupported("a `guard let` of this value", o));
        };
        let (ast::Spawned::Kind(k), ast::SpawnTarget::Single) = (spawn.kind, spawn.into) else {
            return Err(self.unsupported("a reference to a pooled actor", o));
        };
        if kills_anywhere(self.m.p) {
            return Err(self.unsupported(
                "a reference to an actor a `kill` can end (K5's generation check)",
                o,
            ));
        }
        self.spawn_else(o, spawn, otherwise)?;
        let kind = self.m.kind_ix(k);
        self.single_refs.insert(b.slot.0, kind);
        Ok(())
    }

    /// K11: `play` of a sound effect named by its declaration.
    pub(crate) fn play(&mut self, o: &Origin, e: &ast::Expr) -> Result<(), LowerError> {
        let ExprKind::Name(Name::Asset(id)) = e.kind else {
            return Err(self.unsupported("a `play` of a computed sound", o));
        };
        let assets = &self.m.p.assets;
        if assets[id.index()].kind != ast::AssetKind::Sfx {
            return Err(self.unsupported("a `play` of a song", o));
        }
        let n = assets[..id.index()]
            .iter()
            .filter(|a| a.kind == ast::AssetKind::Sfx)
            .count()
            + 1;
        let n = u8::try_from(n).map_err(|_| self.unsupported("a 256th sound effect", o))?;
        self.op(o, Op::Play(n));
        Ok(())
    }

    /// A `proc` call with no parameters and no locals, inlined: its body
    /// runs as the caller's own statements, as K1's call would.
    pub(crate) fn call_stmt(&mut self, o: &Origin, c: &ast::Call) -> Result<(), LowerError> {
        match c.callee {
            Callee::Proc(id) => {
                let decl = &self.m.p.callables[id.index()];
                if !decl.params.is_empty() || !decl.body.locals.is_empty() {
                    return Err(self.unsupported(
                        "a call of a `proc` with parameters or locals (K1 is not built)",
                        o,
                    ));
                }
                if self.inlining.contains(&id.index()) {
                    return Err(self.unsupported("a recursive `proc` call", o));
                }
                self.inlining.push(id.index());
                let done = self.block(&decl.body.block);
                self.inlining.pop();
                done
            }
            Callee::Builtin(ast::Builtin::Center) => Err(self.unsupported(
                "a `center` (the write queue's visible lane, its drain and a font are not built)",
                o,
            )),
            _ => Err(self.unsupported("this call", o)),
        }
    }
}

/// Whether any `kill` statement is in the program.
fn kills_anywhere(p: &ast::Program) -> bool {
    let mut found = false;
    let mut see = |b: &ast::Block| {
        visit(b, &mut |s| found |= matches!(s.kind, StmtKind::Kill(_)));
    };
    for k in &p.kinds {
        for h in &k.handlers {
            see(&h.body.block);
        }
    }
    for s in &p.scenes {
        for h in &s.handlers {
            see(&h.body.block);
        }
        see(&s.script.block);
    }
    for c in &p.callables {
        see(&c.body.block);
    }
    found
}
