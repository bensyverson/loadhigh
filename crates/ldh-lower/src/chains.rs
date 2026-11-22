//! A declared pool's subscript, optional chains and `??` as values (leaf
//! 2pEmZm; patterns.md Errata 250, 251).
//!
//! `pool[i]` is a reference to the member in slot `i`, `none` when that
//! slot holds no live member (spawned before this tick and not killed
//! this tick, as `first` and `for` see it; ldh-interp builtins.rs):
//! [`Op::SlotOf`] reads the slot's address from a table of the group's
//! slots and tests its kind byte, 0 standing for `none`, as a reference
//! value's address does (refs.rs).
//!
//! An optional chain (`r?.f`, `ks[0]?.next?.hp`) is lowered with an exit:
//! each link's reference is tested as it is made, and an absent one jumps
//! to the exit, so nothing after it is evaluated (the optional-chaining
//! design ▸ P7). `a ?? d` lowers `a` as a chain whose exit evaluates `d`
//! into the same place, so `d` runs only where `a` is `none`; `a ?? b ??
//! c` nests to the right, as it parses. A link's field is read through
//! the scratch word (refs.rs's `wRefAt`) and copied out at once, so the
//! next link may set the word again; a field holding a reference is a
//! stored one, its generation tested in the checked form, so a reference
//! to an actor freed since reads `none`. An optional value of any other
//! kind than a reference or a field read through one is refused by name.

use ldh_ir::ast::{self, ExprKind, Name, Origin};
use ldh_ir::lir::{BlockId, Compare, Cond, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::refs::Held;
use crate::values::imm;

impl Lower<'_> {
    /// `dst` = `pool[index]`, `pool` a declared pool or a pool parameter
    /// (its group's byte, each group it can name tested in turn, as
    /// pool_params.rs's `for` does). A pool with no group the code's walk
    /// visits is empty there, so its subscript reads `none`.
    pub(crate) fn pool_index(
        &mut self,
        pool: &ast::Expr,
        index: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let mark = self.next_temp;
        let index = self.expr(index)?;
        if index.ty().bytes() != 1 {
            return Err(self.unsupported("a pool's subscript wider than a byte", o));
        }
        let at = self.temp_of(Scalar::U16, o)?;
        self.per_group(pool, o, &mut |l, group| {
            match group {
                Some(group) => l.op(
                    o,
                    Op::SlotOf {
                        dst: at.clone(),
                        group,
                        index: index.clone(),
                    },
                ),
                None => l.op(
                    o,
                    Op::Copy {
                        dst: at.clone(),
                        src: Operand::Imm {
                            value: 0,
                            ty: Scalar::U16,
                        },
                    },
                ),
            }
            Ok(())
        })?;
        self.op(o, Op::Copy { dst, src: at });
        self.next_temp = mark;
        Ok(())
    }

    /// K6: ends the block in a branch on whether single kind `k`'s slot
    /// passes F1's slot test (its byte 1 to 63: live, not kill-pending).
    pub(crate) fn alive_branch(
        &mut self,
        base: &ast::Expr,
        t: BlockId,
        f: BlockId,
    ) -> Result<(), LowerError> {
        let o = &base.origin;
        let byte = match base.kind {
            ExprKind::Name(Name::Single(k)) => {
                let group = self.single(self.m.kind_ix(k), o)?;
                Operand::Single {
                    group,
                    offset: 0,
                    ty: Scalar::U8,
                }
            }
            // `r.alive` of a reference (patterns.md Errata 253): `none`
            // (a freed actor's, in the checked form) is not live; else
            // its slot's byte takes the same test, copied out of the
            // scratch word at once.
            _ => {
                let v = self.ref_value(base)?;
                let present = self.new_block(o);
                self.finish(
                    o,
                    Term::If {
                        cond: Cond::Compare {
                            op: Compare::Eq,
                            a: v.clone(),
                            b: imm(0, Scalar::U16),
                        },
                        then: f,
                        otherwise: present,
                    },
                );
                self.enter(present);
                let ptr = self.ref_ptr(&v, o)?;
                let b = self.temp_of(Scalar::U8, o)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: b.clone(),
                        src: Operand::Ind {
                            ptr,
                            offset: 0,
                            ty: Scalar::U8,
                        },
                    },
                );
                b
            }
        };
        let mid = self.new_block(o);
        let test = |op, n| Cond::Compare {
            op,
            a: byte.clone(),
            b: imm(n, Scalar::U8),
        };
        self.finish(
            o,
            Term::If {
                cond: test(Compare::Lt, 1),
                then: f,
                otherwise: mid,
            },
        );
        self.enter(mid);
        self.finish(
            o,
            Term::If {
                cond: test(Compare::Le, 63),
                then: t,
                otherwise: f,
            },
        );
        Ok(())
    }

    /// `dst` = `value ?? default`.
    pub(crate) fn coalesce_into(
        &mut self,
        value: &ast::Expr,
        default: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let mark = self.next_temp;
        let (none, done) = (self.new_block(o), self.new_block(o));
        self.chain_into(value, dst.clone(), none)?;
        self.finish(o, Term::Goto(done));
        self.next_temp = mark;
        self.enter(none);
        self.expr_into(default, dst)?;
        self.finish(o, Term::Goto(done));
        self.next_temp = mark;
        self.enter(done);
        Ok(())
    }

    /// The optional `e` into `dst` where it is present; where it is
    /// `none`, a jump to `none` with `dst` unset.
    fn chain_into(&mut self, e: &ast::Expr, dst: Operand, none: BlockId) -> Result<(), LowerError> {
        let o = &e.origin;
        match &e.kind {
            ExprKind::OptField { base, field } => {
                let r = self.temp_of(Scalar::U16, o)?;
                let never = crate::protocols::never_live(self.m, &base.ty);
                self.chain_into(base, r.clone(), none)?;
                // A base whose type has no live value is always `none`, so
                // the link is absent and its field is never read (03 ▸
                // Protocols, Revision 1366).
                if never {
                    self.finish(o, Term::Goto(none));
                    return Ok(());
                }
                let who = crate::calls::ref_ty(self.m, &base.ty).ok_or_else(|| {
                    self.unsupported("a `?.` of a value other than a reference", o)
                })?;
                let slot = self.field_slot(&base.ty, Some(who), *field, o)?;
                let ptr = self.ref_ptr(&r, o)?;
                let leaves: Vec<Operand> = slot
                    .leaves
                    .iter()
                    .map(|l| Operand::Ind {
                        ptr,
                        offset: slot.offset + l.rel,
                        ty: l.ty,
                    })
                    .collect();
                let leaves = self.copied_out(leaves, o)?;
                if crate::refs::is_ref(&e.ty) {
                    // A stored reference: its address where it still
                    // names its actor, else `none`.
                    let v = self.held_value(Held::of_leaves(&leaves)?, o)?;
                    self.op(
                        o,
                        Op::Copy {
                            dst: dst.clone(),
                            src: v,
                        },
                    );
                    return self.absent_jump(dst, none, o);
                }
                let [src] = leaves.as_slice() else {
                    return Err(self.unsupported("a `?.` of a record or vector field", o));
                };
                self.op(
                    o,
                    Op::Copy {
                        dst,
                        src: src.clone(),
                    },
                );
                Ok(())
            }
            _ if crate::refs::is_ref(&e.ty) => {
                let v = self.ref_value(e)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: dst.clone(),
                        src: v,
                    },
                );
                self.absent_jump(dst, none, o)
            }
            _ => {
                let what = format!("{} as an optional value", crate::naming::expr_kind(&e.kind));
                Err(self.unsupported(&what, o))
            }
        }
    }

    /// A jump to `none` where the reference address `r` is 0; the code
    /// goes on in a new block where it is not.
    fn absent_jump(&mut self, r: Operand, none: BlockId, o: &Origin) -> Result<(), LowerError> {
        let present = self.new_block(o);
        self.finish(
            o,
            Term::If {
                cond: Cond::Compare {
                    op: Compare::Eq,
                    a: r,
                    b: Operand::Imm {
                        value: 0,
                        ty: Scalar::U16,
                    },
                },
                then: none,
                otherwise: present,
            },
        );
        self.enter(present);
        Ok(())
    }
}
