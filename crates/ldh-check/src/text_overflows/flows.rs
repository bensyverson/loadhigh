//! Where texts flow in a typed program: each place a text can be held (a
//! [`Slot`]) and every value given to it (a [`Cand`]), and every template,
//! read from the elaborator's tree in one pass over each declaration.
//!
//! What a slot holds and which slot a name names are slots.rs's.

use std::collections::HashMap;

use ldh_ir::ast::{
    self, Arg, CallableId, Callee, DefaultOf, Expr, ExprKind, FieldIx, ForSource, GlobalId, KindId,
    Owner, ParamIx, PatternKind, Place, RecordId, RingOp, SceneId, Spawned, StmtKind, TestStmt,
    Type, Wait,
};
use ldh_ir::reach::{expr_children, stmt_roots};

use super::slots::{Ctx, Holder, Slot, field_slot, place_slots, start_slots};

/// A value given to a slot.
#[derive(Clone, Copy)]
pub(super) enum Cand<'p> {
    Expr(&'p Expr, Ctx),
    Slot(Slot),
}

/// Every slot's values and every template of a program.
pub(super) struct Flows<'p> {
    p: &'p ast::Program,
    pub ids: HashMap<Slot, u32>,
    pub cands: Vec<Vec<Cand<'p>>>,
    /// Each template, where it stands.
    pub templates: Vec<(&'p Expr, Ctx)>,
    /// The items templates are in, as a diagnostic names them.
    pub items: Vec<String>,
    bodies: u32,
}

impl<'p> Flows<'p> {
    /// The flows of program `p`, whose own files number `files` (a std
    /// module's declarations stand past them).
    pub fn collect(p: &'p ast::Program, files: usize) -> Flows<'p> {
        let mut f = Flows {
            p,
            ids: HashMap::new(),
            cands: Vec::new(),
            templates: Vec::new(),
            items: Vec::new(),
            bodies: 0,
        };
        let user = |o: &ast::Origin| (o.file.0 as usize) < files;
        for (i, g) in p.globals.iter().enumerate() {
            let ctx = f.ctx(None, None, user(&g.origin).then(|| decl_word(g)));
            let slot = Slot::Global(GlobalId(i as u32));
            if let Some(v) = &g.value {
                f.give(slot, Cand::Expr(v, ctx));
                f.exprs(v, ctx);
            } else {
                f.start(&g.ty, slot);
            }
        }
        for (i, c) in p.callables.iter().enumerate() {
            let id = CallableId(i as u32);
            let ctx = f.ctx(Some(id), None, user(&c.origin).then(|| callable_word(c)));
            for (j, param) in c.params.iter().enumerate() {
                if let Some(d) = &param.default {
                    let slot = Slot::Default(DefaultOf::Param(id, ParamIx(j as u32)));
                    f.give(slot, Cand::Expr(d, ctx));
                    f.exprs(d, ctx);
                }
            }
            f.walk(&c.body.block, ctx);
        }
        f.records(p, &user);
        f.owners(p, &user);
        for t in &p.tables {
            let rec = t.record;
            let ctx = f.ctx(
                None,
                None,
                user(&t.origin).then(|| format!("table {}", t.name)),
            );
            for row in &t.rows {
                for (cell, field) in row.cells.iter().zip(&t.columns) {
                    f.give(
                        Slot::Field(Holder::Record(rec), *field),
                        Cand::Expr(cell, ctx),
                    );
                    f.exprs(cell, ctx);
                }
            }
            // A column the table leaves out is each row's default, fed to
            // the record's field with every other default in `records`.
        }
        for t in &p.tests {
            let ctx = f.ctx(
                None,
                None,
                user(&t.origin).then(|| format!("test {}", t.name)),
            );
            f.walk(&t.body.block, ctx);
        }
        for r in &p.rasters {
            let ctx = f.ctx(None, None, None);
            r.bands.iter().for_each(|b| f.exprs(&b.value, ctx));
        }
        f
    }

    /// The records' and unions' field defaults.
    fn records(&mut self, p: &'p ast::Program, user: &dyn Fn(&ast::Origin) -> bool) {
        for (i, r) in p.records.iter().enumerate() {
            let ctx = self.ctx(
                None,
                None,
                user(&r.origin).then(|| format!("record {}", r.name)),
            );
            let id = RecordId(i as u32);
            for (j, field) in r.fields.iter().enumerate() {
                let slot = field_slot(Holder::Record(id), j);
                if let Some(d) = &field.default {
                    let of = DefaultOf::Field(id, FieldIx(j as u32));
                    // A place of this record type with no initializer
                    // starts at its fields' defaults (03 Revision 203): a
                    // top-level `var`, an array's elements, an actor's or
                    // scene's field with no default, a table's left-out
                    // column. A field is one slot whichever value holds
                    // it, so the default is a value it always holds.
                    self.give(slot, Cand::Slot(Slot::Default(of)));
                    self.give(Slot::Default(of), Cand::Expr(d, ctx));
                    self.exprs(d, ctx);
                } else {
                    // A field with no default starts at its own type's
                    // start (Revision 203's rule, recursively).
                    self.start(&field.ty, slot);
                }
            }
        }
        for (i, u) in p.unions.iter().enumerate() {
            for (v, variant) in u.variants.iter().enumerate() {
                let ctx = self.ctx(
                    None,
                    None,
                    user(&u.origin).then(|| format!("union {}", u.name)),
                );
                for (j, field) in variant.fields.iter().enumerate() {
                    if let Some(d) = &field.default {
                        let of = DefaultOf::Payload(
                            ast::UnionId(i as u32),
                            ast::VariantIx(v as u32),
                            FieldIx(j as u32),
                        );
                        self.give(Slot::Default(of), Cand::Expr(d, ctx));
                        self.exprs(d, ctx);
                    }
                }
            }
        }
    }

    /// The actor kinds' and scenes' fields, scripts and handlers.
    fn owners(&mut self, p: &'p ast::Program, user: &dyn Fn(&ast::Origin) -> bool) {
        for (i, k) in p.kinds.iter().enumerate() {
            let id = KindId(i as u32);
            let item = user(&k.origin).then(|| format!("actor {}", k.name));
            let ctx = self.ctx(None, Some(Owner::Kind(id)), item);
            for (j, field) in k.fields.iter().enumerate() {
                let slot = field_slot(Holder::Kind(id), j);
                if let Some(d) = &field.decl.default {
                    self.give(slot, Cand::Expr(d, ctx));
                    self.exprs(d, ctx);
                } else {
                    // A field written with no default starts at its own
                    // type's start (03 Revision 203).
                    self.start(&field.decl.ty, slot);
                }
            }
            // A protocol's field is read through one slot and written
            // through another: each kind's field feeds what a read
            // through the protocol sees, and what a write through it
            // reaches feeds each kind's field, so a write bounds every
            // conforming kind while no kind's field reaches a sibling
            // kind's through the protocol (review rv218 F3).
            for conf in &k.conforms {
                for (j, kf) in conf.fields.iter().enumerate() {
                    let read = field_slot(Holder::Protocol(conf.protocol), j);
                    let write = Slot::ProtocolWrite(conf.protocol, FieldIx(j as u32));
                    let ours = Slot::Field(Holder::Kind(id), *kf);
                    self.give(read, Cand::Slot(ours));
                    self.give(ours, Cand::Slot(write));
                }
            }
            self.walk(&k.script.block, ctx);
            for h in &k.handlers {
                self.handler(h, ctx);
            }
        }
        for (i, s) in p.scenes.iter().enumerate() {
            let id = SceneId(i as u32);
            let item = user(&s.origin).then(|| format!("scene {}", s.name));
            let ctx = self.ctx(None, Some(Owner::Scene(id)), item);
            for (j, field) in s.fields.iter().enumerate() {
                let slot = field_slot(Holder::Scene(id), j);
                if let Some(d) = &field.default {
                    self.give(slot, Cand::Expr(d, ctx));
                    self.exprs(d, ctx);
                } else {
                    self.start(&field.ty, slot);
                }
            }
            self.walk(&s.script.block, ctx);
            for h in &s.handlers {
                self.handler(h, ctx);
            }
        }
    }

    /// The slots a place of type `ty` with no initializer starts at (03
    /// Revisions 203 and 204; slots.rs ▸ `start_slots`), fed to `slot`.
    fn start(&mut self, ty: &Type, slot: Slot) {
        for of in start_slots(self.p, ty) {
            self.give(slot, Cand::Slot(of));
        }
    }

    /// A handler of an owner in `ctx`: its body, guard and binders.
    fn handler(&mut self, h: &'p ast::Handler, ctx: Ctx) {
        let ctx = self.next_body(ctx);
        if let ast::Trigger::Event { event, binders } = &h.trigger {
            for (i, b) in binders.iter().enumerate() {
                let from = Slot::Event(*event, i as u32);
                self.give(Slot::Local(ctx.body, b.slot), Cand::Slot(from));
            }
        }
        if let ast::Trigger::When(e) = &h.trigger {
            self.exprs(e, ctx);
        }
        if let Some(e) = &h.when {
            self.exprs(e, ctx);
        }
        self.walk(&h.body.block, ctx);
    }

    /// A context in a body of its own, its item named `item`.
    fn ctx(
        &mut self,
        callable: Option<CallableId>,
        owner: Option<Owner>,
        item: Option<String>,
    ) -> Ctx {
        let item = item.map(|name| {
            self.items.push(name);
            (self.items.len() - 1) as u32
        });
        self.bodies += 1;
        Ctx {
            body: self.bodies,
            callable,
            owner,
            item,
        }
    }

    fn next_body(&mut self, ctx: Ctx) -> Ctx {
        self.bodies += 1;
        Ctx {
            body: self.bodies,
            ..ctx
        }
    }

    /// The slot's id, made on first sight.
    pub fn id(&mut self, slot: Slot) -> u32 {
        let next = self.cands.len() as u32;
        let id = *self.ids.entry(slot).or_insert(next);
        if id == next {
            self.cands.push(Vec::new());
        }
        id
    }

    fn give(&mut self, slot: Slot, cand: Cand<'p>) {
        let id = self.id(slot);
        self.cands[id as usize].push(cand);
    }

    /// Every statement of `block` and its nested blocks, on a stack of its
    /// own (ldh-ir's `visit` lends each statement for the call only).
    fn walk(&mut self, block: &'p ast::Block, ctx: Ctx) {
        let mut stack: Vec<&'p ast::Stmt> = block.iter().rev().collect();
        while let Some(s) = stack.pop() {
            self.stmt(s, ctx);
            for b in nested(s).into_iter().rev() {
                stack.extend(b.iter().rev());
            }
        }
    }

    /// One statement's own flows, and its expressions'.
    fn stmt(&mut self, s: &'p ast::Stmt, ctx: Ctx) {
        let local = |b: &ast::Binder| Slot::Local(ctx.body, b.slot);
        match &s.kind {
            StmtKind::Let { binder, value } => self.give(local(binder), Cand::Expr(value, ctx)),
            StmtKind::Destructure { bindings } => {
                for (b, v) in bindings {
                    self.give(local(b), Cand::Expr(v, ctx));
                }
            }
            StmtKind::Assign { place, value } => self.assign(place, value, ctx),
            StmtKind::If { clauses, .. } | StmtKind::Guard { clauses, .. } => {
                for c in clauses {
                    if let ast::Clause::Let { pattern, value } = c {
                        self.bind(pattern, Cand::Expr(value, ctx), ctx);
                    }
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                for arm in arms {
                    self.bind(&arm.pattern, Cand::Expr(scrutinee, ctx), ctx);
                }
            }
            StmtKind::For {
                source: ForSource::Elements { item, source, .. },
                ..
            } => self.give(local(item), Cand::Expr(source, ctx)),
            StmtKind::Return(Some(e)) => {
                if let Some(c) = ctx.callable {
                    self.give(Slot::Result(c), Cand::Expr(e, ctx));
                }
            }
            StmtKind::Emit { event, args } => {
                for (i, a) in args.iter().enumerate() {
                    self.give(Slot::Event(*event, i as u32), Cand::Expr(a, ctx));
                }
            }
            StmtKind::Call(c) => self.call(c, ctx),
            StmtKind::Await(w) => self.wait(w, ctx),
            StmtKind::Spawn { spawn, .. } => self.spawn(spawn, ctx),
            StmtKind::Test(TestStmt::Set { place, value }) => {
                self.assign(place, value, ctx);
                self.exprs(value, ctx);
            }
            _ => {}
        }
        for e in stmt_roots(s) {
            self.exprs(e, ctx);
        }
    }

    /// Every expression of `root`, the flows each one makes and the
    /// templates among them, on a stack of its own.
    fn exprs(&mut self, root: &'p Expr, ctx: Ctx) {
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            match &e.kind {
                ExprKind::Template(_) => self.templates.push((e, ctx)),
                ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c, ctx),
                ExprKind::Await(w) => self.wait(w, ctx),
                ExprKind::Spawn(sp) => self.spawn(sp, ctx),
                ExprKind::Record { record, fields } => {
                    for (j, v) in fields.iter().enumerate() {
                        self.give(field_slot(Holder::Record(*record), j), Cand::Expr(v, ctx));
                    }
                }
                _ => {}
            }
            stack.extend(expr_children(e));
        }
    }

    /// `place = value`.
    fn assign(&mut self, place: &'p Place, value: &'p Expr, ctx: Ctx) {
        if let Some((_, write)) = place_slots(self.p, place, ctx) {
            self.give(write, Cand::Expr(value, ctx));
        }
    }

    /// Every binder of `pattern`, each given `from`.
    fn bind(&mut self, pattern: &'p ast::Pattern, from: Cand<'p>, ctx: Ctx) {
        let mut stack = vec![pattern];
        while let Some(pat) = stack.pop() {
            match &pat.kind {
                PatternKind::Bind(b) => self.give(Slot::Local(ctx.body, b.slot), from),
                PatternKind::Variant { fields, .. } | PatternKind::Tuple(fields) => {
                    stack.extend(fields)
                }
                _ => {}
            }
        }
    }

    /// A call's arguments, given to its callee's parameters; an `inout`
    /// argument's place and its parameter are one text, each given the
    /// other; a ring's `push` gives its value to the ring.
    fn call(&mut self, c: &'p ast::Call, ctx: Ctx) {
        match c.callee {
            Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => {
                for (j, a) in c.args.iter().enumerate() {
                    let param = Slot::Param(id, ParamIx(j as u32));
                    match a {
                        Arg::Value(e) => self.give(param, Cand::Expr(e, ctx)),
                        Arg::Inout(place) => {
                            if let Some((read, write)) = place_slots(self.p, place, ctx) {
                                self.give(param, Cand::Slot(read));
                                self.give(write, Cand::Slot(param));
                            }
                        }
                    }
                }
            }
            Callee::Ring(RingOp::Push) => {
                if let [Arg::Inout(place), Arg::Value(v)] = c.args.as_slice()
                    && let Some((_, write)) = place_slots(self.p, place, ctx)
                {
                    self.give(write, Cand::Expr(v, ctx));
                }
            }
            _ => {}
        }
    }

    fn wait(&mut self, w: &'p Wait, ctx: Ctx) {
        if let Wait::Task(c) = w {
            self.call(c, ctx);
        }
    }

    /// A spawn's written arguments, given to the kind's fields; through a
    /// protocol they reach every conforming kind's.
    fn spawn(&mut self, sp: &'p ast::Spawn, ctx: Ctx) {
        for a in &sp.args {
            let slot = match sp.kind {
                Spawned::Kind(k) => Slot::Field(Holder::Kind(k), a.field),
                Spawned::Protocol(p) => Slot::ProtocolWrite(p, a.field),
            };
            self.give(slot, Cand::Expr(&a.value, ctx));
        }
    }
}

/// The blocks statement `s` holds, as ldh-ir's `visit` enters them.
fn nested(s: &ast::Stmt) -> Vec<&ast::Block> {
    match &s.kind {
        StmtKind::If {
            then, otherwise, ..
        } => std::iter::once(then).chain(otherwise).collect(),
        StmtKind::Guard { otherwise, .. } => vec![otherwise],
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        StmtKind::While { body, .. }
        | StmtKind::Repeat { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::Suspend { body, .. }
        | StmtKind::AllowTear(body)
        | StmtKind::Cut { body, .. } => vec![body],
        StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
            branches.iter().chain(finally).collect()
        }
        StmtKind::Spawn {
            otherwise: Some(b), ..
        } => vec![b],
        _ => Vec::new(),
    }
}

fn decl_word(g: &ast::GlobalDecl) -> String {
    let word = match g.mutability {
        ast::Mutability::Let => "let",
        ast::Mutability::Var => "var",
    };
    format!("{word} {}", g.name)
}

fn callable_word(c: &ast::CallableDecl) -> String {
    let word = match c.kind {
        ast::CallableKind::Fn => "fn",
        ast::CallableKind::Proc => "proc",
        ast::CallableKind::Task => "task",
    };
    format!("{word} {}", c.name)
}
