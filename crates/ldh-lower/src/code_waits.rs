//! The wait terminators (patterns.md T6-T9: `wait N`, `yield`, `wait
//! press`, `wait until`) and spawns (K3), split from code.rs.

use ldh_ir::ast::{self, Origin, WaitFor};
use ldh_ir::lir::{Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::fold::fold;

impl Lower<'_> {
    pub(crate) fn wait(&mut self, o: &Origin, w: &WaitFor) -> Result<(), LowerError> {
        if self.item.is_some() {
            return Err(self.unsupported("a wait in a `for` body", o));
        }
        let resume = self.new_block(o);
        match w {
            WaitFor::Frames(n) => {
                let Some(n) = fold(self.m.p, n)
                    .map(|v| v.raw())
                    .filter(|&n| (0..=0xFFFF).contains(&n))
                else {
                    return Err(self.unsupported("a `wait` of a computed or wide count", o));
                };
                self.wait_ns.push(n as u32);
                self.finish(
                    o,
                    Term::WaitTicks {
                        n: n as u16,
                        resume,
                    },
                );
            }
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
                self.branch(c, resume, ret)?;
                self.enter(resume);
                return Ok(());
            }
        }
        self.waited(false);
        self.enter(resume);
        Ok(())
    }

    /// K3: the spawn, its arguments stored; with `ok`, whether it found a
    /// slot is stored there.
    pub(crate) fn spawn(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        ok: Option<Operand>,
    ) -> Result<(), LowerError> {
        let ast::Spawned::Kind(k) = spawn.kind else {
            return Err(self.unsupported("a spawn of a protocol", o));
        };
        if let ast::SpawnTarget::Pool(p) = spawn.into
            && self.m.p.pools[p.index()].recycle
        {
            // 04 ▸ 3: a full `recycle` pool's spawn replaces its oldest
            // member at the statement (its `finally` bodies, its generation,
            // the spawn order), none of which the ROM keeps (review rv131 F6).
            return Err(self.unsupported(
                "a spawn into a `recycle` pool (its replacement of the oldest member when full)",
                o,
            ));
        }
        let kind = self.m.kind_ix(k);
        let group = match spawn.into {
            // Every spawn the code lowering meets is one a scene's code
            // reaches, through its calls too (statics.rs ▸ groups).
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
        self.op(
            o,
            Op::Spawn {
                kind,
                group,
                args,
                ok,
            },
        );
        Ok(())
    }
}
