//! A `kill` of another actor (leaf 2pEmZm; 04 ▸ 3). It marks the victim's
//! slot kill-pending, bit 6 of its kind byte (patterns.md §8), as a `kill`
//! of the actor's own slot does (code.rs); the walk's slot test, `emit`'s
//! dispatch, phase 4's slot tests and a `for`'s pass the slot over until
//! phase 5 frees it, as the interpreter's `runs` does (ldh-interp
//! memory.rs). A trail whose code killed its own slot stops at the
//! statement (ldh-interp exec.rs ▸ run's test after every statement): the
//! `kill` itself, through a reference to its own actor, or an `emit` whose
//! handlers killed it. The ROM makes no debug checks (patterns.md), so a
//! `kill` of a reference that reads `none`, where the interpreter stops at
//! its dead-actor check, does nothing.

use ldh_ir::ast::{self, BuiltinValue, ExprKind, Name, Origin, StmtKind};
use ldh_ir::lir::{Arith, Compare, Cond, Op, Operand, ScriptOwner, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::model::Model;
use crate::refs::Held;

/// What stopping a trail at the owner's own kill involves beyond ending it.
#[derive(Default)]
pub(crate) struct StopState {
    /// The statements being lowered, outermost first, counted.
    depth: usize,
    /// The depths of the statements a spawn (whose defaults' code may have
    /// killed the spawner) was lowered in, outermost first: the trail
    /// stops at that statement's end, not at the spawn, as the interpreter
    /// stops it at a step's end (ldh-interp exec.rs ▸ run).
    spawned_in: Vec<usize>,
    /// Set inside code the interpreter runs as a nested run that may begin
    /// with the owner's slot already killed (a placed proc called after a
    /// spawn's defaults ran): a byte that is nonzero when it was. Such
    /// code stops the trail only for a kill made since, as a step does
    /// (ldh-interp exec.rs ▸ run's `was_killed`).
    was: Option<Operand>,
    /// Fields a defaults routine zeroes when its own `kill` of the new
    /// actor ends it: those below the field being computed (ldh-interp
    /// lifecycle.rs ▸ start_fields).
    pub zero: Vec<(u16, Scalar)>,
}

/// What [`Lower::begin_dead_region`] set aside.
pub(crate) struct DeadRegion {
    temps: u8,
    spawned_in: Vec<usize>,
    was: Option<Operand>,
}

/// The kind byte's kill-pending bit (patterns.md §8).
const KILL_PENDING: i64 = 0x40;

fn byte0() -> Scalar {
    Scalar::U8
}

/// The kinds (walk indexes) a value of type `t` can name: a kind, or a
/// protocol's conformers; every kind for any other type.
fn kinds_of(m: &Model<'_>, t: &ast::Type) -> Vec<usize> {
    match t {
        ast::Type::Optional(inner) => kinds_of(m, inner),
        ast::Type::Kind(k) => m.kinds.iter().position(|x| x == k).into_iter().collect(),
        ast::Type::Protocol(p) => crate::protocols::conformers(m, *p),
        _ => (0..m.kinds.len()).collect(),
    }
}

/// Per kind (walk index): whether an `emit` can end one of its slots: a
/// `kill` of another actor anywhere in the program can name it, or one of
/// its own handlers (which an `emit` in its code enters) can `kill` its
/// own slot, through any calls.
pub(crate) fn killable(m: &Model<'_>) -> Vec<bool> {
    let p = m.p;
    let mut out = vec![false; m.kinds.len()];
    let mut self_killers = Vec::new();
    let mut see = |b: &ast::Block| {
        crate::statics::visit(b, &mut |s| {
            if let StmtKind::Kill(ast::KillTarget::Actor(e)) = &s.kind {
                for k in kinds_of(m, &e.ty) {
                    out[k] = true;
                }
            }
        });
    };
    for (i, k) in p.kinds.iter().enumerate() {
        for h in &k.handlers {
            see(&h.body.block);
            let mut own = false;
            ldh_ir::reach::visit_reach(p, &h.body.block, &|_| false, &mut |s| {
                own |= matches!(s.kind, StmtKind::Kill(ast::KillTarget::SelfActor));
            });
            if own && let Some(w) = m.kinds.iter().position(|x| x.index() == i) {
                self_killers.push(w);
            }
        }
        see(&k.script.block);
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
    for k in self_killers {
        out[k] = true;
    }
    out
}

/// Whether a `kill` of a value of type `t`, in callable `id`, can name
/// the actor whose code called it.
pub(crate) fn names_a_caller(m: &Model<'_>, id: usize, t: &ast::Type) -> bool {
    kind_calls(m, id, &kinds_of(m, t))
}

/// Whether the code of any of `kinds` (walk indexes) reaches callable
/// `id` through any chain of calls (reach.rs).
fn kind_calls(m: &Model<'_>, id: usize, kinds: &[usize]) -> bool {
    kinds.iter().any(|&k| {
        let d = &m.p.kinds[m.kinds[k].index()];
        d.handlers
            .iter()
            .map(|h| &h.body.block)
            .chain([&d.script.block])
            .any(|b| {
                crate::reach::reached_callables(m.p, b)
                    .iter()
                    .any(|c| c.index() == id)
            })
            // A field's default runs as the new actor too (field_defaults.rs).
            || {
                let defaults: ast::Block = (d.fields.iter().enumerate())
                    .filter(|(_, f)| f.decl.default.is_some())
                    .filter_map(|(fi, f)| crate::field_defaults::assign(&f.decl, fi).ok())
                    .collect();
                crate::reach::reached_callables(m.p, &defaults)
                    .iter()
                    .any(|c| c.index() == id)
            }
    })
}

impl Lower<'_> {
    /// Whether a value of type `t` may name the running code's own actor.
    fn may_be_own(&self, t: &ast::Type) -> bool {
        match self.owner {
            ScriptOwner::Kind(k) => kinds_of(self.m, t).contains(&k),
            ScriptOwner::Scene(_) => false,
        }
    }

    /// Whether `e` names an actor where [`Lower::actor_field_at`] finds
    /// its slot: a `for` item, an `on hit` binder, a single kind (by name
    /// or through a `guard let` of its spawn), a frame's local or an actor
    /// parameter.
    fn slot_named(&self, e: &ast::Expr) -> bool {
        match &e.kind {
            ExprKind::Name(Name::Single(_) | Name::Param(_) | Name::SelfActor) => true,
            ExprKind::Name(Name::Builtin(BuiltinValue::It)) => self.item.is_some(),
            ExprKind::Name(Name::Local(slot)) => {
                self.item.is_some_and(|(s, _)| s == slot.0)
                    || self.binders.contains(&slot.0)
                    || self.single_refs.contains_key(&slot.0)
                    || self.framed()
            }
            _ => false,
        }
    }

    /// `kill e`, `e` naming another actor (or, through a reference, its
    /// own).
    pub(crate) fn kill_other(&mut self, o: &Origin, e: &ast::Expr) -> Result<(), LowerError> {
        // A value of a protocol no kind conforms to is `none` (03 ▸
        // Protocols, Revision 1366), a defaulted union's payload among
        // them: the interpreter stops at its dead-actor check, and the ROM,
        // which makes no debug checks, does nothing, as for any reference
        // that reads `none` (patterns.md Errata 162). Through a parameter
        // the kill-pending bit went to the byte at `none`'s address
        // (leaf `hOdqLS`).
        if crate::protocols::never_live_ref(self.m, &e.ty) {
            return Ok(());
        }
        // A proc holding a `kill` that can name its caller's own actor is
        // placed in its caller (placed.rs), never a K1 routine, which would
        // return past the stop.
        if let Some(id) = self.routine
            && kind_calls(self.m, id, &kinds_of(self.m, &e.ty))
        {
            return Err(LowerError::Internal(format!(
                "a K1 routine holds a `kill` that can name its caller's own actor at {}",
                self.m.at(o)
            )));
        }
        let (mark, done) = (self.new_block(o), self.new_block(o));
        let byte = if self.slot_named(e) {
            let byte = self.actor_field_at(e, 0, byte0())?;
            // A single kind's slot may be free; the interpreter's `kill`
            // of it stops at its dead-actor check.
            let single = matches!(e.kind, ExprKind::Name(Name::Single(_)))
                || matches!(&e.kind, ExprKind::Name(Name::Local(s)) if self.single_refs.contains_key(&s.0));
            if single {
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Ne,
                            a: byte.clone(),
                            b: Operand::Imm {
                                value: 0,
                                ty: byte0(),
                            },
                        },
                        then: mark,
                        otherwise: done,
                    },
                );
            } else {
                self.finish(o, Term::Goto(mark));
            }
            self.enter(mark);
            byte
        } else {
            let h = self.held(e)?;
            let addr = match &h {
                Held::Value(Operand::Imm { value: 0, .. }) => None,
                Held::Value(v) | Held::Place { addr: v, .. } => Some(v.clone()),
            };
            let Some(addr) = addr else {
                self.finish(o, Term::Goto(done));
                self.enter(done);
                return Ok(());
            };
            self.live_branch(h, o, mark, done)?;
            self.enter(mark);
            let ptr = self.ref_ptr(&addr, o)?;
            Operand::Ind {
                ptr,
                offset: 0,
                ty: byte0(),
            }
        };
        self.op(
            o,
            Op::Bin {
                op: Arith::Or,
                dst: byte.clone(),
                a: byte,
                b: Operand::Imm {
                    value: KILL_PENDING,
                    ty: byte0(),
                },
            },
        );
        self.finish(o, Term::Goto(done));
        self.enter(done);
        if self.may_be_own(&e.ty) {
            self.stop_if_killed(o)?;
        }
        Ok(())
    }

    /// A spawn's defaults' code may have killed the spawner: the trail stops
    /// at the end of the statement holding the spawn, after any store of
    /// its value (04 ▸ 3; question 366).
    pub(crate) fn stop_after_spawn(&mut self) {
        let ScriptOwner::Kind(k) = self.owner else {
            return;
        };
        let depth = self.stops.depth;
        if self.m.killable[k] && self.stops.spawned_in.last() != Some(&depth) {
            self.stops.spawned_in.push(depth);
        }
    }

    /// A statement is about to be lowered: one nested in a statement whose
    /// spawn is waiting for its stop (a body after the condition that
    /// spawned) tests first.
    pub(crate) fn enter_stmt(&mut self, o: &Origin) -> Result<(), LowerError> {
        self.stops.depth += 1;
        if self
            .stops
            .spawned_in
            .last()
            .is_some_and(|&d| d < self.stops.depth)
            && self.has_block()
        {
            self.stop_if_emit_killed(o)?;
        }
        Ok(())
    }

    /// A statement is lowered: the stop its own spawns wait for.
    pub(crate) fn leave_stmt(&mut self, o: &Origin) -> Result<(), LowerError> {
        if self.stops.spawned_in.last() == Some(&self.stops.depth) {
            self.stops.spawned_in.pop();
            if self.has_block() {
                self.stop_if_emit_killed(o)?;
            }
        }
        self.stops.depth -= 1;
        Ok(())
    }

    /// The owner's kind byte, as its code reads it.
    fn own_byte(&self) -> Operand {
        if self.item.is_some() {
            Operand::Saved {
                offset: 0,
                ty: byte0(),
            }
        } else {
            Operand::Base {
                offset: 0,
                ty: byte0(),
            }
        }
    }

    /// The statements' pending spawn stops, set aside for a run of its own
    /// (a `finally` body), to be put back with
    /// [`Lower::restore_pending_stops`].
    pub(crate) fn take_pending_stops(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.stops.spawned_in)
    }

    /// Puts back what [`Lower::take_pending_stops`] set aside.
    pub(crate) fn restore_pending_stops(&mut self, p: Vec<usize>) {
        self.stops.spawned_in = p;
    }

    /// After a wait the trail's steps are new ones, begun alive.
    pub(crate) fn stops_waited(&mut self) {
        self.stops.was = None;
    }

    /// Starts code that runs as a nested run which the owner's slot may
    /// already be killed at: records whether it is, hides the statements'
    /// pending spawn stops (the interpreter's callee goes on whole), and
    /// makes its stop tests fire only for a kill made since. `None` for a
    /// scene's code, whose slot no kill reaches. End it with
    /// [`Lower::end_dead_region`].
    pub(crate) fn begin_dead_region(
        &mut self,
        o: &Origin,
    ) -> Result<Option<DeadRegion>, LowerError> {
        if !matches!(self.owner, ScriptOwner::Kind(_)) {
            return Ok(None);
        }
        let temps = self.next_temp;
        let was = self.temp_of(Scalar::U8, o)?;
        let byte = self.own_byte();
        self.op(
            o,
            Op::Bin {
                op: Arith::And,
                dst: was.clone(),
                a: byte,
                b: Operand::Imm {
                    value: KILL_PENDING,
                    ty: byte0(),
                },
            },
        );
        Ok(Some(DeadRegion {
            temps,
            spawned_in: std::mem::take(&mut self.stops.spawned_in),
            was: self.stops.was.replace(was),
        }))
    }

    /// Ends what [`Lower::begin_dead_region`] began.
    pub(crate) fn end_dead_region(&mut self, r: Option<DeadRegion>) {
        if let Some(r) = r {
            // A wait inside it freed every temporary and the record (code.rs
            // ▸ waited).
            if self.stops.was.is_some() {
                self.next_temp = r.temps;
            }
            self.stops.spawned_in = r.spawned_in;
            self.stops.was = r.was;
        }
    }

    /// A placed proc called in a statement whose spawn is already behind
    /// it: [`Lower::begin_dead_region`] there, else nothing.
    pub(crate) fn begin_call_region(
        &mut self,
        o: &Origin,
    ) -> Result<Option<DeadRegion>, LowerError> {
        if self.stops.spawned_in.last() == Some(&self.stops.depth) {
            self.begin_dead_region(o)
        } else {
            Ok(None)
        }
    }

    /// The zeroing a stop on the owner's own kill does first.
    pub(crate) fn zero_for_kill(&mut self, o: &Origin) {
        for (offset, ty) in self.stops.zero.clone() {
            let dst = if self.item.is_some() {
                Operand::Saved { offset, ty }
            } else {
                Operand::Base { offset, ty }
            };
            self.op(
                o,
                Op::Copy {
                    dst,
                    src: Operand::Imm { value: 0, ty },
                },
            );
        }
    }

    /// After an `emit` in an actor's code: its handlers may have killed
    /// the emitter's own slot.
    pub(crate) fn stop_if_emit_killed(&mut self, o: &Origin) -> Result<(), LowerError> {
        if let ScriptOwner::Kind(k) = self.owner
            && self.m.killable[k]
        {
            self.stop_if_killed(o)?;
        }
        Ok(())
    }

    /// Ends the trail when its own slot is kill-pending, leaving a `for`
    /// over a pool first (its pushed base), as a `kill` of its own slot
    /// ends it (code.rs), and running the `finally` bodies of the races it
    /// is in at the statement (04 ▸ 4). The slot is already marked, as it is
    /// when an own `kill` runs those bodies.
    fn stop_if_killed(&mut self, o: &Origin) -> Result<(), LowerError> {
        let byte = self.own_byte();
        // Bit 6 alone: while a slot's defaults run, its kind byte also
        // holds the reserved bit 7 (lifecycle.rs ▸ spawn), which is no
        // kill. Nothing else reads this byte with bit 7 set, since a
        // trail runs only in a live slot.
        let mark = self.next_temp;
        let bit = self.temp_of(Scalar::U8, o)?;
        self.next_temp = mark;
        self.op(
            o,
            Op::Bin {
                op: Arith::And,
                dst: bit.clone(),
                a: byte,
                b: Operand::Imm {
                    value: KILL_PENDING,
                    ty: byte0(),
                },
            },
        );
        let (dead, on) = (self.new_block(o), self.new_block(o));
        if let Some(was) = self.stops.was.clone() {
            // Already killed when this run began: it goes on.
            let seen = self.new_block(o);
            self.finish(
                o,
                Term::If {
                    cond: Cond::Truthy(bit),
                    then: seen,
                    otherwise: on,
                },
            );
            self.enter(seen);
            self.finish(
                o,
                Term::If {
                    cond: Cond::Truthy(was),
                    then: on,
                    otherwise: dead,
                },
            );
        } else {
            self.finish(
                o,
                Term::If {
                    cond: Cond::Truthy(bit),
                    then: dead,
                    otherwise: on,
                },
            );
        }
        self.enter(dead);
        if self.item.is_some() {
            self.op(o, Op::LeaveFor);
        }
        self.leave_races(o, 0, true)?;
        self.zero_for_kill(o);
        self.kills = true;
        self.finish(o, Term::End(self.end));
        self.enter(on);
        Ok(())
    }
}
