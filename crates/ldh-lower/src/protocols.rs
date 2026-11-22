//! Protocols and sets as the lowering reads them (03 ▸ Protocols;
//! patterns.md F1, Errata 39): which kinds conform, where a protocol's
//! field is, `any` and `all` over a pool or a protocol, whose slot
//! groups a walk visits in the interpreter's order (ldh-interp sets.rs:
//! kinds in declaration order, each kind's pools then its single slot,
//! slots in index order; code_flow.rs ▸ walk_groups), and a protocol no
//! kind conforms to, whose values are never live (Revision 1368):
//! [`never_live`] and [`pattern_cannot_match`] let a narrowing of one, or
//! a test of one that cannot pass, be left unlowered.

use ldh_ir::ast::{self, ExprKind, Name, Origin};
use ldh_ir::lir::{BlockId, Op, Operand, Term};

use crate::LowerError;
use crate::code::Lower;
use crate::frames::ActorTy;
use crate::model::Model;

/// The item slot `it` stands for in `any`'s and `all`'s predicate, which
/// no local has.
const IT: u32 = u32::MAX;

fn imm(value: i64, ty: ldh_tables::Scalar) -> Operand {
    Operand::Imm { value, ty }
}

/// Whether `ty` is an optional reference to a protocol no kind conforms
/// to: no value of it is ever live (03 ▸ Protocols, Revision 1366), so a
/// narrowing of one never holds and a field through one is unreachable.
pub(crate) fn never_live(m: &Model<'_>, ty: &ast::Type) -> bool {
    match ty {
        ast::Type::Optional(inner) => match **inner {
            ast::Type::Protocol(p) => conformers(m, p).is_empty(),
            _ => false,
        },
        _ => false,
    }
}

/// Whether `ty` is a reference to a protocol no kind conforms to, optional
/// or not: no value of it is ever live, so a `kill` of one kills nothing.
pub(crate) fn never_live_ref(m: &Model<'_>, ty: &ast::Type) -> bool {
    match ty {
        ast::Type::Protocol(p) => conformers(m, *p).is_empty(),
        _ => never_live(m, ty),
    }
}

/// Whether a test of `pattern` can never pass, so an arm or clause of it is
/// never taken: a constant, member or row pattern against a never-live
/// optional, whose only value is `none`, and `none` matches none of them
/// (ldh-interp matching.rs; 03 ▸ Protocols, Revision 1368). A binder is no
/// test at all, and a union variant's tag is live whatever its payload's
/// type — a union starts at its first payload at that type's defaults
/// (Revision 800) — so neither is skipped.
pub(crate) fn pattern_cannot_match(m: &Model<'_>, pattern: &ast::Pattern) -> bool {
    match &pattern.kind {
        ast::PatternKind::Const(_) | ast::PatternKind::Member(_) | ast::PatternKind::Row(..) => {
            never_live(m, &pattern.ty)
        }
        // A tuple's components are tested one by one; a component of a
        // never-live optional is one no value can match.
        ast::PatternKind::Tuple(ps) => ps
            .iter()
            .any(|p| never_live(m, &p.ty) || pattern_cannot_match(m, p)),
        _ => false,
    }
}

/// The kinds (walk indexes) conforming to protocol `p`; every kind
/// conforms to the root protocol `Actor`.
pub(crate) fn conformers(m: &Model<'_>, p: ast::ProtocolId) -> Vec<usize> {
    let root = m.p.protocols[p.index()].name == "Actor";
    (0..m.kinds.len())
        .filter(|&k| {
            root || m.p.kinds[m.kinds[k].index()]
                .conforms
                .iter()
                .any(|c| c.protocol == p)
        })
        .collect()
}

impl Lower<'_> {
    /// `any(set, pred)` or `all(set, pred)` into `dst` (patterns.md F1;
    /// ldh-interp builtins.rs): F1 over each group of the pool or the
    /// protocol, `it` each live slot in turn, left on the first slot that
    /// settles the answer.
    pub(crate) fn any_all(
        &mut self,
        any: bool,
        set: &ast::Expr,
        pred: &ast::Expr,
        dst: Operand,
        o: &Origin,
    ) -> Result<(), LowerError> {
        // An array's walk moves no walk base (any_arrays.rs).
        if crate::composite::is_array(&set.ty) {
            return self.any_all_array(any, set, pred, dst, o);
        }
        if self.item.is_some() {
            return Err(self.unsupported("an `any` or `all` inside a `for` body", o));
        }
        // The answer is kept in a temporary while a walk runs, and copied
        // to `dst` after: a destination in the owner's record would be
        // written through the base the walk moves (patterns.md Errata 252).
        let ty = dst.ty();
        let acc = self.temp_of(ty, o)?;
        self.op(
            o,
            Op::Copy {
                dst: acc.clone(),
                src: imm(i64::from(!any), ty),
            },
        );
        let out = self.new_block(o);
        match set.kind {
            ExprKind::Name(Name::Protocol(p)) => {
                let kinds = crate::protocols::conformers(self.m, p);
                for group in self.walk_groups(&kinds, o)? {
                    self.any_all_walk(any, group, pred, &acc, out, o)?;
                }
            }
            // A pool the walk does not visit is empty: the answer is its
            // start value (code_flow.rs ▸ pool_walk); a pool parameter
            // walks the group its byte names (pool_params.rs ▸ per_group).
            _ => self.per_group(set, o, &mut |l, group| match group {
                Some(group) => l.any_all_walk(any, group, pred, &acc, out, o),
                None => Ok(()),
            })?,
        }
        self.finish(o, Term::Goto(out));
        self.enter(out);
        self.op(o, Op::Copy { dst, src: acc });
        Ok(())
    }

    /// F1 over `group`, `it` each live slot: `acc` set to the answer and
    /// a jump to `out` on the first slot that settles it.
    fn any_all_walk(
        &mut self,
        any: bool,
        group: usize,
        pred: &ast::Expr,
        acc: &Operand,
        out: BlockId,
        o: &Origin,
    ) -> Result<(), LowerError> {
        let ty = acc.ty();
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
        self.item = Some((IT, kind));
        self.rebase_trail_locals(true);
        self.for_head = Some(head);
        self.enter(body);
        let (yes, no) = (self.new_block(o), self.new_block(o));
        let lowered = self.branch(pred, yes, no);
        let (settles, next) = if any { (yes, no) } else { (no, yes) };
        if lowered.is_ok() {
            self.enter(settles);
            self.op(
                o,
                Op::Copy {
                    dst: acc.clone(),
                    src: imm(i64::from(any), ty),
                },
            );
            self.op(o, Op::LeaveFor);
            self.finish(o, Term::Goto(out));
            self.enter(next);
            self.finish(o, Term::ForNext { group, body, done });
        }
        self.item = None;
        self.rebase_trail_locals(false);
        self.for_head = None;
        lowered?;
        self.enter(done);
        Ok(())
    }

    /// Where field `f` of an actor of static type `base_ty` is, in an
    /// actor of type `who` (None: the owner's kind): a kind's field, or a
    /// protocol's, by name, at the one offset it has in every conforming
    /// kind the code can meet (06 ▸ Data layout; the per-kind offset table
    /// is not built, so differing offsets are refused by name).
    pub(crate) fn field_slot(
        &self,
        base_ty: &ast::Type,
        who: Option<ActorTy>,
        f: ast::FieldIx,
        o: &Origin,
    ) -> Result<crate::statics::Slot, LowerError> {
        let base_ty = match base_ty {
            ast::Type::Optional(inner) => inner,
            t => t,
        };
        if let ast::Type::Protocol(p) = base_ty {
            let name = &self.m.p.protocols[p.index()]
                .fields
                .get(f.index())
                .ok_or_else(|| LowerError::Internal("a protocol field out of range".into()))?
                .name;
            let kinds = match who {
                Some(ActorTy::Kind(k)) => vec![k],
                _ => crate::protocols::conformers(self.m, *p),
            };
            let mut found: Option<crate::statics::Slot> = None;
            for k in kinds {
                let decl = &self.m.p.kinds[self.m.kinds[k].index()];
                let fi = decl
                    .fields
                    .iter()
                    .position(|d| d.decl.name == *name)
                    .ok_or_else(|| self.unsupported("a protocol field a kind lacks", o))?;
                let slot = self.statics.kind_slot(k, ast::FieldIx(fi as u32))?.clone();
                match &found {
                    Some(s) if s.offset != slot.offset || s.leaves != slot.leaves => {
                        return Err(self.unsupported(
                            &format!(
                                "protocol field `{name}` at two offsets in its kinds (the per-kind offset table)"
                            ),
                            o,
                        ));
                    }
                    Some(_) => {}
                    None => found = Some(slot),
                }
            }
            // A field of a protocol no kind conforms to is reachable only
            // through a union-variant binder's payload (03 ▸ Protocols,
            // Revision 1368): the backend has not caught up with that case,
            // so it refuses by name. A narrowing's body is not lowered
            // (code_flow.rs ▸ if_stmt, stmts.rs ▸ guard, chains.rs ▸
            // chain_into).
            return found
                .ok_or_else(|| self.unsupported("a field of a protocol no kind conforms to", o));
        }
        let k = match who {
            Some(ActorTy::Kind(k)) => k,
            Some(ActorTy::Protocol(_)) => {
                return Err(LowerError::Internal(
                    "a protocol actor of a kind's type".into(),
                ));
            }
            None => match self.owner {
                ldh_ir::lir::ScriptOwner::Kind(k) => k,
                ldh_ir::lir::ScriptOwner::Scene(_) => {
                    return Err(self.unsupported("`self` in a scene", o));
                }
            },
        };
        Ok(self.statics.kind_slot(k, f)?.clone())
    }
}
