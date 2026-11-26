//! Pool parameters (03 ▸ Pool parameters; leaf 8jXhZR, patterns.md
//! Errata 223): a pool passed to a `proc` or `fn` is its slot group's
//! index, one byte in the callee's frame, or [`NO_GROUP`] for a pool with
//! no group the caller's walk visits (one no code spawns into, or no scene
//! the caller runs in holds), which is empty there (code_flow.rs ▸
//! pool_walk). A pool's name as a value is that byte, so an argument may
//! be a parameter passed on or an `if` choosing between pools. A `for`
//! over a parameter tests the byte against each group the parameter's
//! type admits (its kind's pools, or every pool of a kind conforming to
//! its protocol) and walks the one it names, the body lowered once for
//! each as a protocol's walk lowers it (Errata 39). Its `count`,
//! `first`, subscript, `any` and `all` choose their group the same way
//! ([`Lower::per_group`]; Errata 250, 252), and so does a spawn into one
//! (spawn_params.rs).

use ldh_ir::ast::{self, ExprKind, Name, Origin};
use ldh_ir::lir::{Compare, Cond, Operand, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;
use crate::composite::Leaf;

/// The code [`Lower::per_group`] lowers for one group (None: none).
pub(crate) type PerGroup<'f, L> = dyn FnMut(&mut L, Option<usize>) -> Result<(), LowerError> + 'f;

/// The byte of a pool with no group the walk visits.
pub(crate) const NO_GROUP: u8 = 0xFF;

/// Whether `t` is a pool parameter's type.
pub(crate) fn is_pool(t: &ast::Type) -> bool {
    matches!(t, ast::Type::Pool(_) | ast::Type::ProtocolPool(_))
}

/// A pool parameter's leaves in a frame: its group's index.
pub(crate) fn leaves() -> Vec<Leaf> {
    vec![Leaf {
        rel: 0,
        ty: Scalar::U8,
        path: String::new(),
        traced: false,
    }]
}

impl Lower<'_> {
    /// Pool `pid`'s name as a value: its group's index, or [`NO_GROUP`].
    pub(crate) fn pool_value(&self, pid: ast::PoolId, o: &Origin) -> Result<Operand, LowerError> {
        let g = match self.pool_walk(pid, o)? {
            Some(g) => u8::try_from(g)
                .ok()
                .filter(|&g| g != NO_GROUP)
                .ok_or_else(|| self.unsupported("a pool past the 255th slot group", o))?,
            None => NO_GROUP,
        };
        Ok(Operand::Imm {
            value: i64::from(g),
            ty: Scalar::U8,
        })
    }

    /// The slot groups a pool parameter of type `t` can name, in walk
    /// order.
    fn admitted(&self, t: &ast::Type) -> Vec<usize> {
        let kinds: Vec<usize> = match t {
            ast::Type::Pool(k) => vec![self.m.kind_ix(*k)],
            ast::Type::ProtocolPool(p) => crate::protocols::conformers(self.m, *p),
            _ => Vec::new(),
        };
        self.statics
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.pool.is_some() && kinds.contains(&g.kind))
            .map(|(gi, _)| gi)
            .collect()
    }

    /// Lowers `f` once for each slot group `pool` can name (None for a
    /// pool with no group the code's walk visits, empty there), choosing
    /// at run time where `pool` is a parameter: its byte tested against
    /// each group its type admits, as [`Self::pool_param_for`] does. A
    /// declared pool names one group, chosen here.
    pub(crate) fn per_group(
        &mut self,
        pool: &ast::Expr,
        o: &Origin,
        f: &mut PerGroup<'_, Self>,
    ) -> Result<(), LowerError> {
        match pool.kind {
            ExprKind::Name(Name::Pool(pid)) => {
                let g = self.pool_walk(pid, o)?;
                f(self, g)
            }
            ExprKind::Name(Name::Param(_)) if is_pool(&pool.ty) => {
                let byte = self.expr(pool)?;
                self.per_admitted(byte, &pool.ty, o, f)
            }
            _ => Err(self.unsupported("a pool given this way", o)),
        }
    }

    /// [`Self::per_group`] for the pool whose group index is `byte`, of
    /// pool type `ty`: `f` lowered once for each group `ty` admits, behind
    /// a test of `byte` against it, and once for None, behind none (the
    /// byte is [`NO_GROUP`], or no group the walk visits).
    pub(crate) fn per_admitted(
        &mut self,
        byte: Operand,
        ty: &ast::Type,
        o: &Origin,
        f: &mut PerGroup<'_, Self>,
    ) -> Result<(), LowerError> {
        let join = self.new_block(o);
        for group in self.admitted(ty) {
            let (arm, next) = (self.new_block(o), self.new_block(o));
            self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Eq,
                        a: byte.clone(),
                        b: Operand::Imm {
                            value: group as i64,
                            ty: Scalar::U8,
                        },
                    },
                    then: arm,
                    otherwise: next,
                },
            );
            self.enter(arm);
            f(self, Some(group))?;
            self.finish(o, Term::Goto(join));
            self.enter(next);
        }
        f(self, None)?;
        self.finish(o, Term::Goto(join));
        self.enter(join);
        Ok(())
    }

    /// `for item in pool`, `pool` a pool parameter (or any value of a
    /// pool's type): the walk of the group its byte names.
    pub(crate) fn pool_param_for(
        &mut self,
        o: &Origin,
        (item, index): (u32, Option<&ast::Binder>),
        pool: &ast::Expr,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        if !matches!(pool.kind, ExprKind::Name(Name::Param(_))) || !is_pool(&pool.ty) {
            return Err(self.unsupported("a `for` over a pool given this way", o));
        }
        if self.item.is_some() {
            return Err(self.unsupported("a nested `for` over a pool", o));
        }
        let byte = self.expr(pool)?;
        let join = self.new_block(o);
        self.walk_breaks.push(Vec::new());
        for group in self.admitted(&pool.ty) {
            let (walk, next) = (self.new_block(o), self.new_block(o));
            self.finish(
                o,
                Term::If {
                    cond: Cond::Compare {
                        op: Compare::Eq,
                        a: byte.clone(),
                        b: Operand::Imm {
                            value: group as i64,
                            ty: Scalar::U8,
                        },
                    },
                    then: walk,
                    otherwise: next,
                },
            );
            self.enter(walk);
            if let Err(e) = self.for_group(o, (item, index), group, body, None) {
                self.walk_breaks.pop();
                return Err(e);
            }
            self.finish(o, Term::Goto(join));
            self.enter(next);
        }
        self.finish(o, Term::Goto(join));
        for b in self.walk_breaks.pop().unwrap_or_default() {
            self.blocks[b].term = Term::Goto(join);
        }
        self.enter(join);
        Ok(())
    }
}
