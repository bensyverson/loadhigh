//! The wait terminators (patterns.md T6-T9: `wait N`, `yield`, `wait
//! press`, `wait until`) and spawns (K3), split from code.rs.

use ldh_ir::ast::{self, Origin, WaitFor};
use ldh_ir::lir::{Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::fold::fold;

impl Lower<'_> {
    pub(crate) fn wait(&mut self, o: &Origin, w: &WaitFor) -> Result<(), LowerError> {
        let park = match (self.item, self.walk_park) {
            (None, _) => None,
            (Some(_), Some(at)) => Some(self.park_walk(o, at)?),
            (Some(_), None) => return Err(self.unsupported("a wait in a `for` body", o)),
        };
        let resume = self.new_block(o);
        match w {
            WaitFor::Frames(n) => match fold(self.m.p, n).map(|v| v.raw()) {
                Some(k) if (0..=0xFFFF).contains(&k) => {
                    self.wait_ns.push(k as u32);
                    self.finish(
                        o,
                        Term::WaitTicks {
                            n: k as u16,
                            resume,
                        },
                    );
                }
                Some(_) => return Err(self.unsupported("a `wait` past 65,535 ticks", o)),
                // A computed count (patterns.md Errata 156): the T record's
                // timer is two bytes. A count of 0 or below, which the
                // interpreter stops on, is not checked.
                None => {
                    let bytes = match &n.ty {
                        ast::Type::Scalar(s) if s.integer() => s.bytes(),
                        _ => 0,
                    };
                    if !(1..=2).contains(&bytes) {
                        return Err(self
                            .unsupported("a `wait` of a computed count wider than two bytes", o));
                    }
                    let count = self.expr(n)?;
                    self.wait_ns.push(if bytes == 1 { 0xFF } else { 0xFFFF });
                    self.finish(o, Term::WaitTicksOf { n: count, resume });
                }
            },
            WaitFor::Yield => self.finish(o, Term::Yield { resume }),
            WaitFor::Press(b) | WaitFor::Release(b) => {
                let edge = self.new_block(o);
                let ret = self.ret_block(o);
                self.finish(o, Term::WaitEdge { edge, resume });
                let set = if matches!(w, WaitFor::Press(_)) {
                    ast::ButtonSet::Pressed
                } else {
                    ast::ButtonSet::Released
                };
                self.enter(edge);
                let cond = Cond::Button { set, button: *b };
                self.finish(
                    o,
                    Term::If {
                        cond,
                        then: resume,
                        otherwise: ret,
                    },
                );
            }
            WaitFor::Until(c) => {
                let test = self.new_block(o);
                let ret = self.ret_block(o);
                self.finish(o, Term::WaitUntil { cond: test, resume });
                self.until_blocks.push(test);
                self.waited(true);
                self.enter(test);
                // In a walk, the condition is tested with the walk taken
                // up, and parked again while it is false.
                if let Some((at, body, done)) = park {
                    self.op(o, Op::ForResume { body, done, at });
                    let again = self.new_block(o);
                    self.branch(c, resume, again)?;
                    self.enter(again);
                    self.op(o, Op::ForPark { body, done, at });
                    self.finish(o, Term::Goto(ret));
                } else {
                    self.branch(c, resume, ret)?;
                }
                self.enter(resume);
                return Ok(());
            }
        }
        self.waited(false);
        self.enter(resume);
        if let Some((at, body, done)) = park {
            self.op(o, Op::ForResume { body, done, at });
        }
        Ok(())
    }

    /// Parks the walk whose body holds a wait in its owner's bytes at
    /// `at` (patterns.md Errata 256): the walk's loop.
    fn park_walk(
        &mut self,
        o: &Origin,
        at: u16,
    ) -> Result<(u16, ldh_ir::lir::BlockId, ldh_ir::lir::BlockId), LowerError> {
        // The item's generation as its iteration began is a temporary
        // (recycle_refs.rs), which no wait keeps.
        if self.item_gen.is_some() {
            return Err(self.unsupported(
                "a wait in a `for` body where a spawn can replace the item mid-tick",
                o,
            ));
        }
        let Some((body, done)) = self.loops.iter().rev().find_map(|l| match l {
            crate::code_flow::LoopExits::For { body, done, .. } => Some((*body, *done)),
            _ => None,
        }) else {
            return Err(LowerError::Internal("a parked walk with no loop".into()));
        };
        self.op(o, Op::ForPark { body, done, at });
        Ok((at, body, done))
    }

    /// K3: the spawn, its arguments stored; with `ok`, whether it found a
    /// slot is stored there.
    pub(crate) fn spawn(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        ok: Option<Operand>,
    ) -> Result<(), LowerError> {
        self.spawn_at(o, spawn, ok, None)
    }

    /// [`Lower::spawn`], with `at`, a `u16` temporary, given the new
    /// slot's address, or 0 when it found none (a spawn as a value).
    pub(crate) fn spawn_at(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        ok: Option<Operand>,
        at: Option<Operand>,
    ) -> Result<(), LowerError> {
        let ast::Spawned::Kind(k) = spawn.kind else {
            return Err(self.unsupported("a spawn of a protocol", o));
        };
        let recycle = match spawn.into {
            ast::SpawnTarget::Pool(p) => self.m.p.pools[p.index()].recycle.then_some(p),
            _ => None,
        };
        if let Some(p) = recycle {
            // 04 ▸ 3, Revision 216: a replaced member with a trail running
            // dies when that trail regains control, kept aside until then,
            // which the ROM does not build.
            if crate::recycles::may_replace_running(self.m, p, spawn) {
                return Err(self.unsupported(
                    "a spawn into a `recycle` pool from code its own members can run (the replaced member may be the spawner, or an emitter up the stack; 04 ▸ 3, Revision 216)",
                    o,
                ));
            }
            if crate::recycles::arguments_spawn(self.m, spawn) {
                return Err(self.unsupported(
                    "a spawn into a `recycle` pool whose arguments run a proc that spawns (the ROM frees the replaced slot first, so that spawn would take it; the interpreter reserves it)",
                    o,
                ));
            }
            if crate::recycles::points_fill(self.m, p) {
                return Err(self.unsupported(
                    "a spawn into a `recycle` pool that a map's spawn points also fill (a replaced point's actor spends its point)",
                    o,
                ));
            }
        }
        // The interpreter evaluates no argument when the pool is full
        // (ldh-interp lifecycle.rs ▸ spawn_in), where the ROM evaluates
        // them before it looks: told apart by an argument that runs a
        // proc through a record's default (pinned.rs).
        if recycle.is_none()
            && self.m.effectful_defaults
            && spawn
                .args
                .iter()
                .any(|a| crate::pinned::effectful(self.m.p, &a.value, crate::pinned::DEPTH))
        {
            return Err(self.unsupported(
                "a spawn into a pool that can be full whose arguments run a proc through a record's default (the interpreter evaluates none when the pool is full)",
                o,
            ));
        }
        let kind = self.m.kind_ix(k);
        let group = match spawn.into {
            // Every spawn the code lowering meets is one a scene's code
            // reaches, through its calls too (slot_groups.rs): a kind no
            // scene can spawn has no trails (model.rs; question 810 (b)).
            ast::SpawnTarget::Single => self.statics.single_group(kind).ok_or_else(|| {
                LowerError::Internal(format!(
                    "{}: a spawn into a single slot no scene holds",
                    self.m.at(o)
                ))
            })?,
            ast::SpawnTarget::Pool(p) => self.statics.pool_group(p).ok_or_else(|| {
                LowerError::Internal(format!(
                    "{}: a spawn into a pool no scene holds",
                    self.m.at(o)
                ))
            })?,
            ast::SpawnTarget::Param(_) => {
                return Err(self.unsupported("a spawn into a pool parameter", o));
            }
        };
        if recycle.is_some() {
            // The oldest member goes before the arguments are evaluated,
            // as the interpreter's does (recycles.rs).
            self.op(o, Op::Recycle { group });
        }
        let mut args = Vec::new();
        for a in &spawn.args {
            let (offset, ty) = self.statics.kind_field(kind, a.field)?;
            match (&a.value.kind, ty) {
                (ast::ExprKind::Vector { x, y }, None) => {
                    let [at_x, at_y] = self.statics.kind_vector(kind, a.field)?;
                    let x = self.expr(x)?;
                    let y = self.expr(y)?;
                    args.push((at_x, x));
                    args.push((at_y, y));
                }
                (_, Some(_)) => {
                    let v = self.expr(&a.value)?;
                    args.push((offset, v));
                }
                // A record, a leaf at a time into its field's leaves.
                (_, None) => {
                    let slot = self.statics.kind_slot(kind, a.field)?.clone();
                    let parts = self.parts(&a.value)?;
                    if parts.len() != slot.leaves.len() {
                        return Err(self.unsupported("this spawn argument", o));
                    }
                    for (l, p) in slot.leaves.iter().zip(parts) {
                        args.push((slot.offset + l.rel, p));
                    }
                }
            }
        }
        // A kind whose defaults are code (field_defaults.rs): the spawn
        // calls it, so the temporaries held are kept as a call's.
        let live_temps = (!self.statics.kind_defaults[kind].is_empty())
            .then(|| self.next_temp.min(crate::code::TEMPS));
        self.op(
            o,
            Op::Spawn {
                kind,
                group,
                args,
                ok,
                at,
                live_temps,
            },
        );
        Ok(())
    }
}
