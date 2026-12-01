//! A trail's locals live across a wait (06 ▸ Trails; patterns.md Errata
//! 157). A script's locals are temporaries, which no wait keeps
//! (patterns.md §1); a local some wait separates from a later use of it
//! is kept instead where its owner keeps state across waits, as a
//! `repeat`'s counter is (repeats.rs): hidden bytes after the owner's
//! declared fields, each slot of a pool its own, a scene's in its record
//! in the scene union. A task's locals are its frame's already
//! (frames.rs), and a `proc`'s or `fn`'s never meet a wait.
//!
//! Which locals: a forward walk of each trail's code (not its tasks' or
//! callees', which keep their own), marking every bound local at each
//! statement that can wait, and at the head of a loop whose body can
//! wait; a use of a marked local claims it storage. A `race`'s or `par`'s
//! later branches start with every local marked. A range `for` whose body
//! waits keeps its binder (the counter, read at the foot) whatever the
//! walk finds. S7's hand-lowering keeps the same values the same way,
//! as fields of the actor's slot (fixtures/roms/s7/include/platformer.inc).
//! A use the walk misses meets the lowering's own refusal of a local
//! whose temporary a wait ended, never wrong code.

use std::collections::HashMap;

use ldh_check::Waits;
use ldh_ir::ast::{self, Clause, ExprKind, Name, Origin, PatternKind, StmtKind};
use ldh_ir::lir::Operand;

use crate::code::Lower;
use crate::composite::{leaves, size};
use crate::refs::RefForm;

/// Where a trail local is kept: its first byte's offset in its owner's
/// record, and its type. The bytes are reserved for the wider reference
/// form (a checked reference's generation byte included), since the
/// form is chosen from the whole program after the records are laid out;
/// the leaves are laid from `offset` in the program's form at use.
#[derive(Clone, Debug)]
pub(crate) struct TrailLocal {
    pub offset: u16,
    pub bytes: u16,
    pub ty: ast::Type,
}

/// The locals of an owner's trails (`blocks`) live across a wait, placed
/// from `*next` on in the order the walk finds them; a local of a type
/// with no leaves is left out (its use is refused where it is lowered).
pub(crate) fn place(
    p: &ast::Program,
    blocks: &[&ast::Block],
    next: &mut u16,
) -> HashMap<Origin, TrailLocal> {
    let mut out = HashMap::new();
    for b in blocks {
        for (origin, ty) in live_across(p, b) {
            // A walk's copy has a buffer of its own (snapshots.rs).
            if out.contains_key(&origin) || origin.link == ast::Link::Hidden(ast::Hidden::Snapshot)
            {
                continue;
            }
            // An array of references has leaves only in the address form
            // (repeats.rs ▸ hold).
            let lay = |refs| leaves(p, &ty, refs);
            let Some(lv) = lay(RefForm::Checked).or_else(|| lay(RefForm::Address)) else {
                continue;
            };
            let bytes = size(&lv);
            out.insert(
                origin,
                TrailLocal {
                    offset: *next,
                    bytes,
                    ty,
                },
            );
            *next += bytes;
        }
    }
    out
}

/// Whether some trail of the program keeps a reference to an actor in a
/// local across a wait: a place that outlives a tick (ends.rs ▸
/// stores_ref).
pub(crate) fn holds_ref_across(p: &ast::Program) -> bool {
    let bodies =
        p.kinds
            .iter()
            .flat_map(|k| std::iter::once(&k.script).chain(k.handlers.iter().map(|h| &h.body)))
            .chain(p.scenes.iter().flat_map(|s| {
                std::iter::once(&s.script).chain(s.handlers.iter().map(|h| &h.body))
            }));
    bodies.into_iter().any(|b| {
        live_across(p, &b.block)
            .iter()
            .any(|(_, ty)| crate::ends::holds_ref(p, ty))
    })
}

/// The binders of `block`'s locals some wait separates from a later use,
/// with their types, in the order the walk meets the uses. A handler's
/// body starts with its `on E(…)`'s binders bound.
pub(crate) fn live_across(p: &ast::Program, block: &ast::Block) -> Vec<(Origin, ast::Type)> {
    let mut w = Walk {
        p,
        bound: HashMap::new(),
        out: Vec::new(),
    };
    if let Some((e, binders)) = event_binders(p, block) {
        for (b, ty) in binders.iter().zip(&p.events[e.index()].payload) {
            w.bind(b, ty);
        }
    }
    w.block(block);
    w.out
}

/// The event and payload binders of the `on E(…)` handler whose body is
/// `block` itself.
fn event_binders<'p>(
    p: &'p ast::Program,
    block: &ast::Block,
) -> Option<(ast::EventId, &'p [ast::Binder])> {
    p.kinds
        .iter()
        .flat_map(|k| &k.handlers)
        .chain(p.scenes.iter().flat_map(|s| &s.handlers))
        .find(|h| std::ptr::eq(&h.body.block, block))
        .and_then(|h| match &h.trigger {
            ast::Trigger::Event { event, binders } => Some((*event, binders.as_slice())),
            _ => None,
        })
}

/// A bound local: its binder's origin, its type, and whether a wait has
/// passed since it was bound.
type Bound = (Origin, ast::Type, bool);

struct Walk<'p> {
    p: &'p ast::Program,
    bound: HashMap<u32, Bound>,
    out: Vec<(Origin, ast::Type)>,
}

impl Walk<'_> {
    fn claim(&mut self, origin: Origin, ty: &ast::Type) {
        if !self.out.iter().any(|(o, _)| *o == origin) {
            self.out.push((origin, ty.clone()));
        }
    }

    fn bind(&mut self, b: &ast::Binder, ty: &ast::Type) {
        self.bound.insert(b.slot.0, (b.origin, ty.clone(), false));
    }

    fn bind_pattern(&mut self, pat: &ast::Pattern) {
        match &pat.kind {
            PatternKind::Bind(b) => self.bind(b, &pat.ty),
            PatternKind::Tuple(ps) | PatternKind::Variant { fields: ps, .. } => {
                for q in ps {
                    self.bind_pattern(q);
                }
            }
            _ => {}
        }
    }

    fn waited(&mut self) {
        for v in self.bound.values_mut() {
            v.2 = true;
        }
    }

    fn use_slot(&mut self, slot: u32) {
        if let Some((origin, ty, true)) = self.bound.get(&slot).cloned() {
            self.claim(origin, &ty);
        }
    }

    fn expr(&mut self, e: &ast::Expr) {
        if let ExprKind::Name(Name::Local(slot)) = &e.kind {
            self.use_slot(slot.0);
        }
        for x in crate::reach::expr_children(e) {
            self.expr(x);
        }
    }

    fn place(&mut self, pl: &ast::Place) {
        if let ast::PlaceBase::Name(Name::Local(slot)) = &pl.base {
            self.use_slot(slot.0);
        }
        if let ast::PlaceBase::ActorField { actor, .. } = &pl.base {
            self.expr(actor);
        }
        for seg in &pl.segs {
            if let ast::PlaceSeg::Index { index, .. } = seg {
                self.expr(index);
            }
        }
    }

    fn can_wait(&self, s: &ast::Stmt) -> bool {
        crate::waits::stmt_waits(self.p, s) != Some(Waits::Never)
    }

    fn body_waits(&self, b: &ast::Block) -> bool {
        crate::waits::body_waits(self.p, b) != Some(Waits::Never)
    }

    fn block(&mut self, b: &ast::Block) {
        for s in b {
            self.stmt(s);
        }
    }

    /// Walks `b` from the state before it, then keeps that state with
    /// each local marked if a wait passed in `b` (its own binders end
    /// with it).
    fn branch(
        &mut self,
        before: &HashMap<u32, Bound>,
        b: &ast::Block,
        merged: &mut HashMap<u32, Bound>,
    ) {
        self.bound = before.clone();
        self.block(b);
        for (k, v) in merged.iter_mut() {
            if let Some((_, _, true)) = self.bound.get(k) {
                v.2 = true;
            }
        }
    }

    fn branches<'b>(&mut self, bs: impl IntoIterator<Item = &'b ast::Block>) {
        let before = self.bound.clone();
        let mut merged = before.clone();
        for b in bs {
            self.branch(&before, b, &mut merged);
        }
        self.bound = merged;
    }

    /// A `race`'s or `par`'s branches: as [`Self::branches`], but a later
    /// one first runs at its own record's turn, which no temporary
    /// survives to (races.rs).
    fn concurrent(&mut self, bs: &[ast::Block]) {
        let before = self.bound.clone();
        let mut later = before.clone();
        later.values_mut().for_each(|v| v.2 = true);
        let mut merged = before.clone();
        for (i, b) in bs.iter().enumerate() {
            let from = if i == 0 { &before } else { &later };
            self.branch(from, b, &mut merged);
        }
        self.bound = merged;
    }

    fn clauses(&mut self, clauses: &[Clause]) {
        for c in clauses {
            match c {
                Clause::Test(x) => self.expr(x),
                Clause::Let { pattern, value } => {
                    self.expr(value);
                    // A spawn of a single kind names its one slot, kept
                    // nowhere (stmts.rs ▸ guard; patterns.md K7).
                    let single = matches!(&value.kind, ExprKind::Spawn(s)
                        if s.into == ast::SpawnTarget::Single);
                    if !single {
                        self.bind_pattern(pattern);
                    }
                }
            }
        }
    }

    fn stmt(&mut self, s: &ast::Stmt) {
        match &s.kind {
            StmtKind::Let { binder, value } => {
                self.expr(value);
                if self.can_wait(s) {
                    self.waited();
                }
                self.bind(binder, &value.ty);
            }
            StmtKind::Destructure { bindings } => {
                for (_, v) in bindings {
                    self.expr(v);
                }
                for (b, v) in bindings {
                    self.bind(b, &v.ty);
                }
            }
            StmtKind::Assign { place, value } => {
                self.expr(value);
                if self.can_wait(s) {
                    self.waited();
                }
                self.place(place);
            }
            StmtKind::Call(c) => {
                for a in &c.args {
                    match a {
                        ast::Arg::Value(x) => self.expr(x),
                        ast::Arg::Inout(pl) => self.place(pl),
                    }
                }
            }
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => {
                let outer = self.bound.clone();
                self.clauses(clauses);
                let empty = Vec::new();
                let inner = self.bound.clone();
                let mut merged = inner.clone();
                self.branch(&inner, then, &mut merged);
                // The `else` sees none of the clauses' binders.
                self.branch(&outer, otherwise.as_ref().unwrap_or(&empty), &mut merged);
                merged.retain(|k, _| outer.contains_key(k));
                self.bound = merged;
            }
            StmtKind::Guard { clauses, otherwise } => {
                self.clauses(clauses);
                self.branches([otherwise]);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                let before = self.bound.clone();
                let mut merged = before.clone();
                for a in arms {
                    self.bound = before.clone();
                    self.bind_pattern(&a.pattern);
                    if let Some(g) = &a.guard {
                        self.expr(g);
                    }
                    let inner = self.bound.clone();
                    self.branch(&inner, &a.body, &mut merged);
                }
                self.bound = merged;
            }
            StmtKind::While { cond, max, body } => {
                if let Some(m) = max {
                    self.expr(m);
                }
                self.looped(body);
                self.expr(cond);
                self.branches([body]);
            }
            StmtKind::Repeat { count, body } => {
                self.expr(count);
                self.looped(body);
                self.branches([body]);
            }
            StmtKind::For { source, body } => {
                let waits = self.body_waits(body);
                let before = self.bound.clone();
                match source {
                    ast::ForSource::Range {
                        binder, from, to, ..
                    } => {
                        self.expr(from);
                        self.expr(to);
                        self.looped(body);
                        self.bind(binder, &from.ty);
                        if waits {
                            self.claim(binder.origin, &from.ty);
                        }
                    }
                    ast::ForSource::Elements { source, .. } => {
                        self.expr(source);
                        self.looped(body);
                    }
                    ast::ForSource::Pool { pool, .. } => {
                        self.expr(pool);
                        self.looped(body);
                    }
                    ast::ForSource::Protocol { .. } | ast::ForSource::Table { .. } => {
                        self.looped(body);
                    }
                }
                let inner = self.bound.clone();
                let mut merged = inner.clone();
                self.branch(&inner, body, &mut merged);
                merged.retain(|k, _| before.contains_key(k));
                self.bound = merged;
            }
            StmtKind::Race { branches, finally } | StmtKind::Par { branches, finally } => {
                self.concurrent(branches);
                if self.can_wait(s) {
                    self.waited();
                }
                if let Some(f) = finally {
                    self.block(f);
                }
            }
            StmtKind::Spawn { spawn, otherwise } => {
                for a in &spawn.args {
                    self.expr(&a.value);
                }
                if let Some(b) = otherwise {
                    self.branches([b]);
                }
            }
            StmtKind::Cut { body, .. }
            | StmtKind::Suspend { body, .. }
            | StmtKind::AllowTear(body) => {
                let waits = self.can_wait(s);
                if waits {
                    self.waited();
                }
                self.block(body);
                if waits {
                    self.waited();
                }
            }
            StmtKind::Wait(ast::WaitFor::Until(c)) => {
                // Read at each tick it waits, after the first.
                self.expr(c);
                self.waited();
                self.expr(c);
            }
            _ => {
                for x in crate::reach::stmt_roots(s) {
                    self.expr(x);
                }
                if self.can_wait(s) {
                    self.waited();
                }
            }
        }
    }

    /// A loop's head: reached again past a wait in its body.
    fn looped(&mut self, body: &ast::Block) {
        if self.body_waits(body) {
            self.waited();
        }
    }
}

impl Lower<'_> {
    /// The storage of the local `b` binds, as its leaves, where it lives
    /// across a wait in a trail's code; None for a temporary's local or
    /// a frame's.
    pub(crate) fn trail_local(&self, b: &ast::Binder) -> Option<Vec<Operand>> {
        self.trail_local_at(b.origin).map(|(cells, _)| cells)
    }

    /// As [`Lower::trail_local`] for the binder at `origin`, with its type.
    pub(crate) fn trail_local_at(&self, origin: Origin) -> Option<(Vec<Operand>, ast::Type)> {
        if self.framed() {
            return None;
        }
        let l = self.statics.repeats(self.owner).locals.get(&origin)?;
        let lv = leaves(self.m.p, &l.ty, self.m.refs)?;
        let cells = lv
            .iter()
            .map(|x| self.owner_cell(l.offset + x.rel, x.ty))
            .collect();
        Some((cells, l.ty.clone()))
    }

    /// A byte of the owner's record: through the base the walk saved
    /// while a `for` item is the base (repeats.rs ▸ repeat_counter).
    fn owner_cell(&self, offset: u16, ty: ldh_tables::Scalar) -> Operand {
        if self.item.is_some() {
            Operand::Saved { offset, ty }
        } else {
            Operand::Base { offset, ty }
        }
    }

    /// Names `slot` by its storage `cells` for the code after its binding:
    /// a wait leaves it bound (code.rs ▸ kill_locals).
    pub(crate) fn bind_trail_local(&mut self, slot: u32, ty: &ast::Type, cells: Vec<Operand>) {
        self.stored.insert(slot);
        self.dead.retain(|&k| k != slot);
        if crate::composite::is_composite(ty)
            || crate::composite::is_array(ty)
            || self.checked_ref(ty)
            || cells.len() != 1
        {
            self.local_parts.insert(slot, cells);
        } else if let Some(c) = cells.into_iter().next() {
            self.locals.insert(slot, c);
        }
    }

    /// `let x = value` where `x` lives across a wait: into its storage.
    pub(crate) fn let_trail_local(
        &mut self,
        o: &Origin,
        binder: &ast::Binder,
        value: &ast::Expr,
        cells: Vec<Operand>,
    ) -> Result<(), crate::LowerError> {
        // A scalar is computed in a temporary first: a value lowered
        // through a walk (`any`, `all`) writes its destination while the
        // walk's item is the base, where an owner's cell is not.
        match cells.as_slice() {
            [cell]
                if !crate::composite::is_composite(&value.ty)
                    && !crate::composite::is_array(&value.ty) =>
            {
                let t = self.temp_of(cell.ty(), o)?;
                self.expr_into(value, t.clone())?;
                self.op(
                    o,
                    ldh_ir::lir::Op::Copy {
                        dst: cell.clone(),
                        src: t,
                    },
                );
            }
            _ => self.copy_into(o, cells.clone(), value)?,
        }
        self.bind_trail_local(binder.slot.0, &value.ty, cells);
        Ok(())
    }

    /// Moves the stored locals between the owner's base and the base a
    /// `for` walk saved (`saved`), as the walk's item takes the base.
    pub(crate) fn rebase_trail_locals(&mut self, saved: bool) {
        let swap = |op: &mut Operand| {
            *op = match (saved, op.clone()) {
                (true, Operand::Base { offset, ty }) => Operand::Saved { offset, ty },
                (false, Operand::Saved { offset, ty }) => Operand::Base { offset, ty },
                (_, other) => other,
            };
        };
        for slot in self.stored.clone() {
            if let Some(op) = self.locals.get_mut(&slot) {
                swap(op);
            }
            if let Some(ops) = self.local_parts.get_mut(&slot) {
                ops.iter_mut().for_each(swap);
            }
        }
    }
}
