//! `match` (03 ▸ Unions; 04 §5; patterns.md Errata 105): the scrutinee's
//! leaves held once in temporaries, then a compare chain, each arm's
//! pattern tested against them in order, its binders bound and its guard
//! branched on, the first arm that passes entered; when none passes (a
//! guard on every arm that fails) the `match` does nothing, as the
//! interpreter's does (ldh-interp matching.rs). Arms are lowered after
//! the chain, each from the state the chain left, so one arm's wait does
//! not end what another arm reads.

use std::collections::HashMap;

use ldh_ir::ast::{self, Origin, PatternKind};
use ldh_ir::lir::{BlockId, Compare, Cond, Op, Operand, Term};

use crate::LowerError;
use crate::code::{Lower, Turn};

/// A binder a pattern binds (its slot and its origin), and the scrutinee
/// leaves it names.
pub(crate) type Binding = (u32, Origin, Vec<Operand>);

/// What lowering one branch (a `match`'s arm, an `if`'s side) may change
/// that its sibling must start without.
pub(crate) struct ArmState {
    pub(crate) turn: Turn,
    locals: HashMap<u32, Operand>,
    local_parts: HashMap<u32, Vec<Operand>>,
    dead: Vec<u32>,
    dead_binders: Vec<u32>,
    binders: Vec<u32>,
    next_temp: u8,
}

impl Lower<'_> {
    pub(crate) fn match_stmt(
        &mut self,
        o: &Origin,
        scrutinee: &ast::Expr,
        arms: &[ast::Arm],
    ) -> Result<(), LowerError> {
        let leaves = self.held_leaves(scrutinee)?;
        let mut taken: Vec<(BlockId, &ast::Arm, Vec<Binding>)> = Vec::new();
        for arm in arms {
            // An arm whose test a never-live optional's only value, `none`,
            // cannot pass is not lowered (03 ▸ Protocols, Revision 1368);
            // its body still checks. A variant's arm is always lowered: its
            // test is the tag.
            if crate::protocols::pattern_cannot_match(self.m, &arm.pattern) {
                continue;
            }
            // Each block a test falls into is made before the block it
            // fails to, so that it follows the test and costs no jump.
            let mut next = None;
            let mut binds = Vec::new();
            self.pattern_test(&arm.pattern, &leaves, &mut next, &mut binds)?;
            self.bind(&arm.origin, &binds)?;
            // With no guard, the body follows the last test in its block.
            let take = match &arm.guard {
                Some(g) => {
                    let take = self.new_block(&arm.origin);
                    let fail = self.fail_block(&mut next, &arm.origin);
                    self.branch(g, take, fail)?;
                    take
                }
                None => self.here(&arm.origin),
            };
            taken.push((take, arm, binds));
            // After an arm that always passes, the rest are never reached.
            let fail = self.fail_block(&mut next, &arm.origin);
            self.enter(fail);
        }
        let join = self.new_block(o);
        self.finish(o, Term::Goto(join));
        let before = self.arm_state();
        let mut turn = before.turn;
        let mut ended = false;
        for (take, arm, binds) in taken {
            self.restore(&before);
            self.enter(take);
            self.bind_names(&binds);
            self.block(&arm.body)?;
            if self.reached() {
                self.finish(&arm.origin, Term::Goto(join));
            }
            turn = turn.join(self.turn);
            ended |= self.ended_since(&before);
        }
        self.join_branches(&before, ended, turn);
        self.enter(join);
        Ok(())
    }

    /// The scrutinee's leaves, each in a temporary of its own, so that an
    /// arm's writes to what the scrutinee read do not reach its binders:
    /// a temporary is kept as it is only where no write can reach it, one
    /// the value was computed into or a local's that nothing writes
    /// (review rv165 F1).
    pub(crate) fn held_leaves(&mut self, e: &ast::Expr) -> Result<Vec<Operand>, LowerError> {
        let o = &e.origin;
        let leaves = self.parts(e)?;
        leaves
            .into_iter()
            .map(|v| {
                if matches!(v, Operand::Tmp { .. }) && !self.in_written_local(&v) {
                    return Ok(v);
                }
                let t = self.temp_of(v.ty(), o)?;
                self.op(
                    o,
                    Op::Copy {
                        dst: t.clone(),
                        src: v,
                    },
                );
                Ok(t)
            })
            .collect()
    }

    /// Whether temporary `v` shares a byte with a temporary of a local
    /// some statement writes (written.rs).
    fn in_written_local(&self, v: &Operand) -> bool {
        let bytes = |o: &Operand| match *o {
            Operand::Tmp { index, ty } => {
                let at = u16::from(index);
                Some(at..at + ty.bytes() as u16)
            }
            _ => None,
        };
        let Some(r) = bytes(v) else {
            return false;
        };
        let overlaps = |o: &Operand| bytes(o).is_some_and(|q| q.start < r.end && r.start < q.end);
        let singles = self
            .locals
            .iter()
            .map(|(k, o)| (k, std::slice::from_ref(o)));
        let parts = self.local_parts.iter().map(|(k, v)| (k, v.as_slice()));
        singles
            .chain(parts)
            .any(|(k, os)| self.written.contains(k) && os.iter().any(overlaps))
    }

    /// Ends the current block in `p`'s tests of `leaves`, each failing to
    /// `next` (made at the first test), and leaves open the block where every test passed;
    /// collects the binders it binds.
    pub(crate) fn pattern_test(
        &mut self,
        p: &ast::Pattern,
        leaves: &[Operand],
        next: &mut Option<BlockId>,
        binds: &mut Vec<Binding>,
    ) -> Result<(), LowerError> {
        let o = &p.origin;
        let (value, leaf) = match (&p.kind, leaves) {
            (PatternKind::Wild, _) => return Ok(()),
            (PatternKind::Bind(b), _) => {
                binds.push((b.slot.0, b.origin, leaves.to_vec()));
                return Ok(());
            }
            (PatternKind::Tuple(ps), [x, y]) if ps.len() == 2 => {
                self.pattern_test(&ps[0], std::slice::from_ref(x), next, binds)?;
                return self.pattern_test(&ps[1], std::slice::from_ref(y), next, binds);
            }
            (PatternKind::Const(c), [leaf]) => (c.raw(), leaf),
            (PatternKind::Member(m), [leaf]) => (i64::from(m.0), leaf),
            // A row is its index, as in the interpreter (table.rs).
            (PatternKind::Row(_, r), [leaf]) => (i64::from(r.0), leaf),
            // The tag, then each payload field's sub-pattern against the
            // field seen through the payload's bytes (unions.rs).
            (PatternKind::Variant { variant, fields }, [tag, ..]) => {
                self.test_eq(tag, variant.index() as i64, next, o);
                let payload = self.payload_fields(&p.ty, variant.index(), leaves, o)?;
                for (sub, field) in fields.iter().zip(&payload) {
                    self.pattern_test(sub, field, next, binds)?;
                }
                return Ok(());
            }
            (PatternKind::None, _) => return Err(self.unsupported("a `none` arm", o)),
            (PatternKind::Text(_), _) => return Err(self.unsupported("a text pattern", o)),
            _ => {
                let what = format!("{} in a `match` here", crate::naming::pattern_kind(&p.kind));
                return Err(self.unsupported(&what, o));
            }
        };
        self.test_eq(leaf, value, next, o);
        Ok(())
    }

    /// Ends the current block in a test of `leaf` against `value`, failing
    /// to `next` (made at the first test), and enters the block it passes
    /// to.
    fn test_eq(&mut self, leaf: &Operand, value: i64, next: &mut Option<BlockId>, o: &Origin) {
        let pass = self.new_block(o);
        let next = self.fail_block(next, o);
        let cond = Cond::Compare {
            op: Compare::Eq,
            a: leaf.clone(),
            b: Operand::Imm {
                value,
                ty: leaf.ty(),
            },
        };
        self.finish(
            o,
            Term::If {
                cond,
                then: pass,
                otherwise: next,
            },
        );
        self.enter(pass);
    }

    /// `guard let P = u else { … }` of a union `u`: `match`'s tests, the
    /// `else` block where one fails (it never falls through, so the code
    /// after it starts from the state before it), the binders bound after.
    pub(crate) fn guard_variant(
        &mut self,
        o: &Origin,
        pattern: &ast::Pattern,
        value: &ast::Expr,
        otherwise: &ast::Block,
    ) -> Result<(), LowerError> {
        let leaves = self.held_leaves(value)?;
        let fail = self.new_block(o);
        let (mut next, mut binds) = (Some(fail), Vec::new());
        self.pattern_test(pattern, &leaves, &mut next, &mut binds)?;
        let ok = self.new_block(o);
        self.finish(o, Term::Goto(ok));
        let before = self.arm_state();
        self.enter(fail);
        self.block(otherwise)?;
        if self.reached() {
            return Err(LowerError::Internal(
                "a `guard let`'s `else` that falls through".into(),
            ));
        }
        self.restore(&before);
        self.enter(ok);
        self.bind(o, &binds)
    }

    /// The block an arm's failed tests go to, made at its first use.
    fn fail_block(&mut self, next: &mut Option<BlockId>, o: &Origin) -> BlockId {
        *next.get_or_insert_with(|| self.new_block(o))
    }

    /// Binds `binds` for the guard and the body: in a frame, by copying
    /// the leaves into the binder's slot; elsewhere the binder names the
    /// temporaries themselves ([`Lower::bind_names`]), or, where a wait
    /// separates it from a use (trail_frames.rs), the owner's bytes the
    /// leaves are copied into here.
    pub(crate) fn bind(&mut self, o: &Origin, binds: &[Binding]) -> Result<(), LowerError> {
        if !self.framed() {
            for (_, origin, leaves) in binds {
                if let Some((cells, _)) = self.stored_binder(*origin, leaves) {
                    for (dst, src) in cells.into_iter().zip(leaves) {
                        self.op(
                            o,
                            Op::Copy {
                                dst,
                                src: src.clone(),
                            },
                        );
                    }
                }
            }
            self.bind_names(binds);
            return Ok(());
        }
        for (slot, _, leaves) in binds {
            let dst = self.frame_local(ast::LocalSlot(*slot), o)?;
            for (d, s) in dst.into_iter().zip(leaves) {
                self.op(
                    o,
                    Op::Copy {
                        dst: d,
                        src: s.clone(),
                    },
                );
            }
        }
        Ok(())
    }

    /// The owner's bytes a binder's value lives in across a wait, and its
    /// type, where the walk kept it (trail_frames.rs) in leaves of the
    /// scrutinee's own shape; None for a temporary's.
    fn stored_binder(
        &self,
        origin: Origin,
        leaves: &[Operand],
    ) -> Option<(Vec<Operand>, ast::Type)> {
        let (cells, ty) = self.trail_local_at(origin)?;
        let same =
            cells.len() == leaves.len() && cells.iter().zip(leaves).all(|(c, l)| c.ty() == l.ty());
        same.then_some((cells, ty))
    }

    pub(crate) fn bind_names(&mut self, binds: &[Binding]) {
        if self.framed() {
            return;
        }
        for (slot, origin, leaves) in binds {
            self.binder_origins.insert(*slot, *origin);
            if let Some((cells, ty)) = self.stored_binder(*origin, leaves) {
                self.bind_trail_local(*slot, &ty, cells);
                continue;
            }
            match leaves.as_slice() {
                [one] => {
                    self.locals.insert(*slot, one.clone());
                }
                many => {
                    self.local_parts.insert(*slot, many.to_vec());
                }
            }
        }
    }

    /// Whether the branch just lowered ended, by waiting, a local or binder
    /// `before` held.
    pub(crate) fn ended_since(&self, before: &ArmState) -> bool {
        before.locals.keys().any(|k| !self.locals.contains_key(k))
            || before
                .local_parts
                .keys()
                .any(|k| !self.local_parts.contains_key(k))
            || before.binders.iter().any(|b| !self.binders.contains(b))
    }

    /// The state past the branches' join: `before`'s, at `turn`. A branch
    /// that waited (`ended`) ended every temporary local on its path, so
    /// past the join none is held.
    pub(crate) fn join_branches(&mut self, before: &ArmState, ended: bool, turn: Turn) {
        self.restore(before);
        if ended {
            self.kill_locals();
        }
        self.turn = turn;
    }

    pub(crate) fn arm_state(&self) -> ArmState {
        ArmState {
            turn: self.turn,
            locals: self.locals.clone(),
            local_parts: self.local_parts.clone(),
            dead: self.dead.clone(),
            dead_binders: self.dead_binders.clone(),
            binders: self.binders.clone(),
            next_temp: self.next_temp,
        }
    }

    pub(crate) fn restore(&mut self, s: &ArmState) {
        self.turn = s.turn;
        self.locals.clone_from(&s.locals);
        self.local_parts.clone_from(&s.local_parts);
        self.dead.clone_from(&s.dead);
        self.dead_binders.clone_from(&s.dead_binders);
        self.binders.clone_from(&s.binders);
        self.next_temp = s.next_temp;
    }
}
