//! The statement and declaration half of [`crate::typed_ast`]'s walk.

use ldh_ir::ast::{AssetKind, KindId, Music, SceneId};
use ldh_ir::ast::{
    Body, Clause, Expr, FieldDecl, ForSource, Handler, KillTarget, MenuOption, MenuSource, Owner,
    Param, Place, PlaceBase, PlaceSeg, Spawn, SpawnArg, Spawned, Speed, Stmt, StmtKind, TestStmt,
    Trigger, Type, Wait, WaitFor,
};

use crate::typed_ast::{COND, COUNT, PLACE, Walk};

fn integer(t: &Type) -> bool {
    matches!(t, Type::Scalar(s) if s.integer())
}

impl<'p> Walk<'p> {
    /// Walks every declaration and body of the program.
    pub(crate) fn program(&mut self) {
        let p = self.program;
        self.assets();
        for g in &p.globals {
            self.declared(&g.origin, &g.ty);
            if let Some(v) = &g.value {
                self.expr(v);
                self.same(PLACE, &v.origin, &v.ty, &g.ty);
            }
        }
        for r in &p.records {
            self.fields(&r.fields);
        }
        for r in &p.protocols {
            self.fields(&r.fields);
        }
        for u in &p.unions {
            for v in &u.variants {
                self.fields(&v.fields);
            }
        }
        for e in &p.events {
            for t in &e.payload {
                self.declared(&e.origin, t);
            }
        }
        for (i, k) in p.kinds.iter().enumerate() {
            self.owner = Some(Owner::Kind(KindId(i as u32)));
            for f in &k.fields {
                self.fields(std::slice::from_ref(&f.decl));
            }
            self.handlers(&k.handlers);
            self.body(&k.script);
        }
        for (i, s) in p.scenes.iter().enumerate() {
            self.owner = Some(Owner::Scene(SceneId(i as u32)));
            self.fields(&s.fields);
            self.handlers(&s.handlers);
            self.body(&s.script);
        }
        self.owner = None;
        for c in &p.callables {
            self.params(&c.params);
            self.declared(&c.origin, &c.returns);
            self.params = &c.params;
            self.returns = Some(&c.returns);
            self.body(&c.body);
            self.params = &[];
            self.returns = None;
        }
        for t in &p.tables {
            let Some(record) = p.records.get(t.record.index()) else {
                continue;
            };
            for row in &t.rows {
                for (cell, col) in row.cells.iter().zip(&t.columns) {
                    self.expr(cell);
                    if let Some(f) = record.fields.get(col.index()) {
                        self.same(PLACE, &cell.origin, &cell.ty, &f.ty);
                    }
                }
            }
        }
        for r in &p.rasters {
            for b in &r.bands {
                self.expr(&b.value);
            }
        }
        for t in &p.tests {
            self.body(&t.body);
        }
    }

    fn fields(&mut self, fields: &[FieldDecl]) {
        for f in fields {
            self.declared(&f.origin, &f.ty);
            if let Some(d) = &f.default {
                self.expr(d);
                self.same(PLACE, &d.origin, &d.ty, &f.ty);
            }
        }
    }

    fn params(&mut self, params: &[Param]) {
        for p in params {
            self.declared(&p.origin, &p.ty);
            if let Some(d) = &p.default {
                self.expr(d);
                self.same(PLACE, &d.origin, &d.ty, &p.ty);
            }
        }
    }

    fn handlers(&mut self, handlers: &'p [Handler]) {
        for h in handlers {
            self.locals = &h.body.locals;
            if let Trigger::When(c) = &h.trigger {
                self.cond(c);
            }
            if let Some(c) = &h.when {
                self.cond(c);
            }
            self.block(&h.body.block);
        }
        self.locals = &[];
    }

    fn body(&mut self, b: &'p Body) {
        let outer = std::mem::replace(&mut self.locals, &b.locals);
        for l in &b.locals {
            if !self.exists(&l.ty) {
                let o = b.block.first().map(|s| s.origin);
                if let Some(o) = o {
                    self.declared(&o, &l.ty);
                }
            }
        }
        self.block(&b.block);
        self.locals = outer;
    }

    fn cond(&mut self, c: &Expr) {
        self.expr(c);
        self.same(COND, &c.origin, &c.ty, &Type::BOOL);
    }

    fn count(&mut self, c: &Expr) {
        self.expr(c);
        self.is(COUNT, &c.origin, integer(&c.ty), &c.ty);
    }

    fn block(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn opt_block(&mut self, b: &Option<Vec<Stmt>>) {
        if let Some(b) = b {
            self.block(b);
        }
    }

    fn local(&mut self, slot: usize, value: &Expr) {
        self.expr(value);
        if let Some(l) = self.locals.get(slot) {
            let want = l.ty.clone();
            self.same(PLACE, &value.origin, &value.ty, &want);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Error => self.error_node(&s.origin),
            StmtKind::Let { binder, value } => self.local(binder.slot.index(), value),
            StmtKind::Destructure { bindings } => {
                for (b, v) in bindings {
                    self.local(b.slot.index(), v);
                }
            }
            StmtKind::Assign { place, value } | StmtKind::Test(TestStmt::Set { place, value }) => {
                self.place(place);
                self.expr(value);
                self.same(PLACE, &value.origin, &value.ty, &place.ty);
            }
            StmtKind::Call(c) => self.args(&s.origin, c),
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => {
                self.clauses(clauses);
                self.block(then);
                self.opt_block(otherwise);
            }
            StmtKind::Guard { clauses, otherwise } => {
                self.clauses(clauses);
                self.block(otherwise);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    if let Some(g) = &a.guard {
                        self.cond(g);
                    }
                    self.block(&a.body);
                }
            }
            StmtKind::While { cond, max, body } => {
                self.cond(cond);
                if let Some(m) = max {
                    self.count(m);
                }
                self.block(body);
            }
            StmtKind::Repeat { count, body } => {
                self.count(count);
                self.block(body);
            }
            StmtKind::For { source, body } => {
                self.for_source(source);
                self.block(body);
            }
            StmtKind::Return(Some(v)) => {
                self.expr(v);
                if let Some(want) = self.returns {
                    self.same(PLACE, &v.origin, &v.ty, want);
                }
            }
            StmtKind::Wait(w) => match w {
                WaitFor::Frames(n) => self.count(n),
                WaitFor::Until(c) => self.cond(c),
                _ => {}
            },
            StmtKind::Await(w) => self.wait(w),
            StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
                for b in branches {
                    self.block(b);
                }
                self.opt_block(finally);
            }
            StmtKind::Spawn { spawn, otherwise } => {
                self.spawn(spawn);
                self.opt_block(otherwise);
            }
            StmtKind::Emit { event, args } => {
                let payload = self.program.events.get(event.index()).map(|e| &e.payload);
                for (i, a) in args.iter().enumerate() {
                    self.expr(a);
                    if let Some(t) = payload.and_then(|p| p.get(i)) {
                        self.same(PLACE, &a.origin, &a.ty, t);
                    }
                }
            }
            StmtKind::Kill(KillTarget::Actor(e)) => self.expr(e),
            StmtKind::Cut { body, .. }
            | StmtKind::Suspend { body, .. }
            | StmtKind::AllowTear(body) => self.block(body),
            StmtKind::Text(t) => {
                self.expr(&t.text);
                self.expr(&t.x);
                self.expr(&t.y);
                if let Some(Speed::Frames(n)) = &t.speed {
                    self.expr(n);
                }
            }
            StmtKind::Test(t) => self.test(t),
            StmtKind::Play(e) => self.handle(e, AssetKind::Sfx),
            StmtKind::Music(Music::Play(e)) => self.handle(e, AssetKind::Song),
            _ => {}
        }
    }

    /// A `play` or `music` operand: a handle of `kind`.
    fn handle(&mut self, e: &Expr, kind: AssetKind) {
        self.expr(e);
        self.same(PLACE, &e.origin, &e.ty, &Type::Asset(kind));
    }

    fn test(&mut self, t: &TestStmt) {
        match t {
            TestStmt::HoldFor { frames, .. } | TestStmt::Tick(frames) => self.count(frames),
            TestStmt::HoldUntil { cond, within, .. } => {
                self.cond(cond);
                self.count(within);
            }
            TestStmt::Expect(c) => self.cond(c),
            TestStmt::ExpectWithin { frames, cond } => {
                self.count(frames);
                self.cond(cond);
            }
            _ => {}
        }
    }

    fn clauses(&mut self, clauses: &[Clause]) {
        for c in clauses {
            match c {
                Clause::Test(e) => self.cond(e),
                Clause::Let { value, .. } => self.expr(value),
            }
        }
    }

    fn for_source(&mut self, f: &ForSource) {
        match f {
            ForSource::Range { from, to, .. } => {
                self.expr(from);
                self.expr(to);
            }
            ForSource::Elements { source, .. } => self.expr(source),
            ForSource::Pool { pool, .. } => self.expr(pool),
            _ => {}
        }
    }

    pub(crate) fn place(&mut self, p: &Place) {
        self.declared(&p.origin, &p.ty);
        if let PlaceBase::ActorField { actor, .. } = &p.base {
            self.expr(actor);
        }
        for seg in &p.segs {
            if let PlaceSeg::Index { index, .. } = seg {
                self.expr(index);
                let ok = integer(&index.ty) || matches!(index.ty, Type::Index(..) | Type::Row(..));
                self.is(COUNT, &index.origin, ok, &index.ty);
            }
        }
    }

    pub(crate) fn spawn(&mut self, s: &Spawn) {
        for SpawnArg { field, value } in &s.args {
            self.expr(value);
            if let Spawned::Kind(k) = s.kind {
                let decl = self.program.kinds.get(k.index());
                if let Some(f) = decl.and_then(|d| d.fields.get(field.index())) {
                    self.same(PLACE, &value.origin, &value.ty, &f.decl.ty);
                }
            }
        }
    }

    pub(crate) fn wait(&mut self, w: &Wait) {
        match w {
            Wait::Task(c) => {
                // The task's arguments are where a mismatch would be seen;
                // a call of none has none to check.
                let o = c.args.first().map(|a| match a {
                    ldh_ir::ast::Arg::Value(e) => e.origin,
                    ldh_ir::ast::Arg::Inout(p) => p.origin,
                });
                if let Some(o) = o {
                    self.args(&o, c);
                }
            }
            Wait::Say { text, speed } => {
                self.expr(text);
                if let Some(Speed::Frames(n)) = speed {
                    self.expr(n);
                }
            }
            Wait::Fade { frames, .. } => self.count(frames),
            Wait::Dialog { text, choice } => {
                self.expr(text);
                if let Some(c) = choice {
                    self.expr(c);
                }
            }
            Wait::Menu(m) => {
                match &m.source {
                    MenuSource::Items(items) => items.iter().for_each(|i| self.expr(i)),
                    MenuSource::Targets(t) => self.expr(t),
                }
                for o in &m.options {
                    match o {
                        MenuOption::At { x, y } => {
                            self.expr(x);
                            self.expr(y);
                        }
                        MenuOption::Disabled(xs) => xs.iter().for_each(|x| self.expr(x)),
                        MenuOption::Start(x) => self.expr(x),
                        _ => {}
                    }
                }
            }
        }
    }
}
