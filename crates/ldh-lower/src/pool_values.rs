//! `pool.count` and `pool.first` of a declared pool as values (leaf
//! 2pEmZm; patterns.md Errata 237): the pool's live members, those
//! spawned before this tick and not killed (ldh-interp builtins.rs ▸
//! member), which are what F1's walk visits (patterns.md Errata 4), so
//! each is a walk of the pool's group as `any` is (protocols.rs): `count`
//! adds one a member; `first` takes the first member's slot address
//! through the scratch word (refs.rs's `wRefAt`) and leaves the walk.

use ldh_ir::ast::{self, ExprKind, Origin};
use ldh_ir::lir::{Arith, Op, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The `for` item's slot standing for the walk's base (as `any`'s `it`).
const ITEM: u32 = u32::MAX - 1;

/// Whether the program reads some pool's `first`, or keeps a spawn as a
/// value (spawn_values.rs), either of which makes a reference value that
/// a `kill` or a test reads through the scratch word whatever form its
/// stored references take.
pub(crate) fn needs_scratch(p: &ast::Program) -> bool {
    let mut found = false;
    let mut see = |e: &ast::Expr| {
        let first = matches!(&e.kind, ExprKind::Call(c)
            if c.callee == ast::Callee::Builtin(ast::Builtin::First));
        // An optional chain reads each link through the word (chains.rs).
        // So does a pool's subscript (chains.rs).
        let subscript = matches!(&e.kind, ExprKind::Index { base, .. }
            if crate::pool_params::is_pool(&base.ty)
                || matches!(base.kind, ExprKind::Name(ast::Name::Pool(_))));
        // And `alive` of a reference (values.rs ▸ alive_branch).
        let alive = matches!(&e.kind, ExprKind::Alive(b)
            if !matches!(b.kind, ExprKind::Name(ast::Name::Single(_))));
        found |= first
            || subscript
            || alive
            || matches!(e.kind, ExprKind::Spawn(_) | ExprKind::OptField { .. });
    };
    let bodies = p
        .kinds
        .iter()
        .flat_map(|k| std::iter::once(&k.script).chain(k.handlers.iter().map(|h| &h.body)))
        .chain(
            p.scenes
                .iter()
                .flat_map(|s| std::iter::once(&s.script).chain(s.handlers.iter().map(|h| &h.body))),
        )
        .chain(p.callables.iter().map(|c| &c.body));
    for b in bodies {
        crate::statics::visit(&b.block, &mut |s| {
            for x in crate::reach::stmt_roots(s) {
                walk(x, &mut see);
            }
        });
    }
    found
}

fn walk(e: &ast::Expr, f: &mut dyn FnMut(&ast::Expr)) {
    f(e);
    for x in crate::reach::expr_children(e) {
        walk(x, f);
    }
}

impl Lower<'_> {
    /// `dst` = `pool.count` (`first` false) or `pool.first`, `pool` a
    /// declared pool's name.
    pub(crate) fn pool_count_first(
        &mut self,
        first: bool,
        pool: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let what = if first { "first" } else { "count" };
        if self.item.is_some() {
            let w = format!("the built-in `{what}` inside a `for` body");
            return Err(self.unsupported(&w, o));
        }
        // Kept in a temporary while the walk runs: a destination in the
        // owner's record would be read through the base the walk moves.
        let ty = dst.ty();
        let acc = self.temp_of(ty, o)?;
        let zero = Operand::Imm { value: 0, ty };
        self.op(
            o,
            Op::Copy {
                dst: acc.clone(),
                src: zero,
            },
        );
        // A pool parameter's walk is the group its byte names
        // (pool_params.rs ▸ per_group).
        self.per_group(pool, o, &mut |l, group| match group {
            Some(group) => l.count_first_walk(first, group, &acc, o),
            None => Ok(()),
        })?;
        self.op(o, Op::Copy { dst, src: acc });
        Ok(())
    }

    /// The walk of `group` adding one to `acc` a member (`first` false),
    /// or setting it to the first member's address and leaving.
    fn count_first_walk(
        &mut self,
        first: bool,
        group: usize,
        acc: &Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let ty = acc.ty();
        let at = if first {
            Some(self.scratch_word(o)?)
        } else {
            None
        };
        let kind = self.statics.groups[group].kind;
        let (body, done) = (self.new_block(o), self.new_block(o));
        let head = self.here(o);
        self.finish(
            o,
            Term::ForPool {
                group,
                body,
                done,
                snap: None,
            },
        );
        self.item = Some((ITEM, kind));
        self.rebase_trail_locals(true);
        self.for_head = Some(head);
        self.enter(body);
        match at {
            Some(at) => {
                self.op(
                    o,
                    Op::Addr {
                        dst: at,
                        of: Operand::Base {
                            offset: 0,
                            ty: Scalar::U8,
                        },
                    },
                );
                self.op(
                    o,
                    Op::Copy {
                        dst: acc.clone(),
                        src: Operand::Abs {
                            address: at,
                            ty: Scalar::U16,
                        },
                    },
                );
                self.op(o, Op::LeaveFor);
                self.finish(o, Term::Goto(done));
            }
            None => {
                self.op(
                    o,
                    Op::Bin {
                        op: Arith::Add,
                        dst: acc.clone(),
                        a: acc.clone(),
                        b: Operand::Imm { value: 1, ty },
                    },
                );
                self.finish(o, Term::ForNext { group, body, done });
            }
        }
        self.item = None;
        self.rebase_trail_locals(false);
        self.for_head = None;
        self.enter(done);
        Ok(())
    }

    /// The scratch word's address (refs.rs's `wRefAt`).
    fn scratch_word(&self, o: &Origin) -> Result<u16, LowerError> {
        self.statics
            .words
            .iter()
            .find(|w| w.name == crate::refs::REF_AT)
            .map(|w| w.address)
            .ok_or_else(|| {
                LowerError::Internal(format!("{}: no scratch word for `first`", self.m.at(o)))
            })
    }
}
