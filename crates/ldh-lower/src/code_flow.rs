//! Branches and loops (patterns.md §6, §7; F1 for `for` over a pool),
//! split from code.rs: the turns each join can run at, and a loop that
//! waits carrying no local across its back edge.

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{BlockId, Op, Term};

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::reach::visit_reach;
use crate::waits;

/// Where `break` and `continue` go from an enclosing loop's body.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LoopExits {
    /// A `loop`, `while` or `repeat`: its head and its exit, and whether a
    /// `break` or `continue` in the body jumped to either (repeats.rs ▸
    /// repeat_stmt reads it, a `repeat` whose count and body say its exit
    /// can never be reached).
    Plain {
        head: BlockId,
        exit: BlockId,
        jumped: bool,
    },
    /// One slot group's loop of a `for` walk (F1): `continue` steps to
    /// the group's next slot; `break` restores the saved base and leaves
    /// the whole walk, past every group of a protocol's, by a jump
    /// [`Lower::walk_breaks`] aims once the last group's end is known.
    For {
        group: usize,
        body: BlockId,
        done: BlockId,
    },
}

impl Lower<'_> {
    pub(crate) fn if_stmt(
        &mut self,
        o: &Origin,
        clauses: &[ast::Clause],
        then: &ast::Block,
        otherwise: Option<&ast::Block>,
    ) -> Result<(), LowerError> {
        let t = self.new_block(o);
        let join = self.new_block(o);
        let f = if otherwise.is_some() {
            self.new_block(o)
        } else {
            join
        };
        // A narrowing of a `P?` whose protocol no kind conforms to never
        // holds, so the clauses after it and the `then` block are
        // unreachable and are not lowered; the `else` path runs (03 ▸
        // Protocols, Revision 1368). A union variant's pattern is a tag
        // test, which can pass whatever its payload's type, so it is not
        // one of these (protocols.rs ▸ pattern_cannot_match).
        let mut holds = true;
        for (i, c) in clauses.iter().enumerate() {
            let next = if i + 1 == clauses.len() {
                t
            } else {
                self.new_block(o)
            };
            match c {
                ast::Clause::Test(e) => self.branch(e, next, f)?,
                ast::Clause::Let { pattern, value } => {
                    self.if_let(o, pattern, value, next, f)?;
                    if crate::protocols::never_live(self.m, &value.ty) {
                        holds = false;
                        break;
                    }
                }
            }
            self.enter(next);
        }
        // Each side starts from the state the clauses left, so one side's
        // wait does not end what the other reads (as a `match`'s arms).
        let before = self.arm_state();
        let mut after_then = before.turn;
        let mut ended = false;
        // With no `else`, its path is the join itself.
        let mut reaches = otherwise.is_none();
        if holds {
            self.enter(t);
            self.block(then)?;
            after_then = self.turn;
            ended = self.ended_since(&before);
            if self.reached() {
                self.finish(o, Term::Goto(join));
                reaches = true;
            }
        }
        self.restore(&before);
        if let Some(other) = otherwise {
            self.enter(f);
            self.block(other)?;
            ended |= self.ended_since(&before);
            if self.reached() {
                self.finish(o, Term::Goto(join));
                reaches = true;
            }
        }
        let turn = self.turn.join(after_then);
        self.join_branches(&before, ended, turn);
        // An `if` whose every branch has ended enters no join: nothing
        // reaches what follows it (Revision 1368). A `guard let`'s `else`
        // that leaves in every branch is then closed, as the interpreter
        // reads it.
        if reaches {
            self.enter(join);
        }
        Ok(())
    }

    /// `if let b = r`, `r` an optional reference (patterns.md Errata 39):
    /// `b` (a frame local) = `r`'s address (and its generation, where the
    /// reference keeps one: refs.rs), then a branch on its being none.
    pub(crate) fn if_let(
        &mut self,
        o: &Origin,
        pattern: &ast::Pattern,
        value: &ast::Expr,
        t: ldh_ir::lir::BlockId,
        f: ldh_ir::lir::BlockId,
    ) -> Result<(), LowerError> {
        // A union's variant: `match`'s tests, failing to `f` (matches.rs).
        if crate::unions::is_union(&value.ty) {
            let leaves = self.held_leaves(value)?;
            let (mut next, mut binds) = (Some(f), Vec::new());
            self.pattern_test(pattern, &leaves, &mut next, &mut binds)?;
            self.bind(o, &binds)?;
            self.finish(o, ldh_ir::lir::Term::Goto(t));
            return Ok(());
        }
        let ast::PatternKind::Bind(b) = &pattern.kind else {
            let what = format!(
                "an `if let` of {}",
                crate::naming::pattern_kind(&pattern.kind)
            );
            return Err(self.unsupported(&what, o));
        };
        if crate::calls::ref_ty(self.m, &value.ty).is_none() {
            return Err(self.unsupported("an `if let` of a value other than a reference", o));
        }
        // In a script, `b` is its owner's storage where it lives across a
        // wait (trail_frames.rs), temporaries otherwise (Errata 158).
        let dst = if self.framed() {
            self.frame_local(b.slot, o)?
        } else if let Some(cells) = self.trail_local(b) {
            cells
        } else {
            let lv =
                crate::composite::leaves(self.m.p, &pattern.ty, self.m.refs).ok_or_else(|| {
                    self.unsupported("an `if let` of a value other than a reference", o)
                })?;
            let mut cells = Vec::new();
            for l in lv {
                cells.push(self.temp_of(l.ty, o)?);
            }
            cells
        };
        let held = crate::refs::Held::of_leaves(&dst)?;
        self.copy_into(o, dst.clone(), value)?;
        if !self.framed() {
            let stored = self.trail_local(b).is_some();
            if stored {
                self.bind_trail_local(b.slot.0, &pattern.ty, dst);
            } else if let [one] = dst.as_slice() {
                self.locals.insert(b.slot.0, one.clone());
            } else {
                self.local_parts.insert(b.slot.0, dst);
            }
        }
        self.live_branch(held, o, t, f)?;
        Ok(())
    }

    pub(crate) fn while_stmt(
        &mut self,
        o: &Origin,
        cond: &ast::Expr,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        // A body that waits reaches its head again past the wait: a local
        // from before the loop read in it is live across that wait, and
        // the head runs at the trail's own turn as well as at the entry's
        // (and, past a `wait until`, unstored). Every state the body
        // reaches is within the head's, so the exit's is the head's too.
        let waits = waits::body_waits(self.m.p, body) != Some(Waits::Never);
        if waits {
            self.kill_locals();
            let mut until = false;
            visit_reach(self.m, body, &mut |s| {
                until |= matches!(s.kind, StmtKind::Wait(ast::WaitFor::Until(_)));
            });
            self.turn = self.turn.join(Turn {
                nested: false,
                own: true,
                unstored: until,
            });
        }
        let head_turn = self.turn;
        let head = self.new_block(o);
        self.finish(o, Term::Goto(head));
        let b = self.new_block(o);
        let exit = self.new_block(o);
        self.enter(head);
        self.branch(cond, b, exit)?;
        self.loops.push(LoopExits::Plain {
            head,
            exit,
            jumped: false,
        });
        self.enter(b);
        self.block(body)?;
        if self.reached() {
            self.finish(o, Term::Goto(head));
        }
        self.loops.pop();
        if waits {
            self.turn = head_turn;
        }
        self.enter(exit);
        Ok(())
    }

    pub(crate) fn for_stmt(
        &mut self,
        o: &Origin,
        source: &ast::ForSource,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        let (item, index, groups) = match source {
            ast::ForSource::Range {
                binder,
                from,
                to,
                inclusive,
            } => return self.range_for(o, binder, (from, to), *inclusive, body),
            ast::ForSource::Pool { index, item, pool } => {
                let ast::ExprKind::Name(ast::Name::Pool(pid)) = pool.kind else {
                    return self.pool_param_for(o, (item.slot.0, index.as_ref()), pool, body);
                };
                (
                    item,
                    index.as_ref(),
                    self.pool_walk(pid, o)?.into_iter().collect(),
                )
            }
            ast::ForSource::Protocol { item, protocol } => {
                let kinds = crate::protocols::conformers(self.m, *protocol);
                (item, None, self.walk_groups(&kinds, o)?)
            }
            // A walk over an array or a table that for_arrays.rs left as it
            // was, for its reason.
            ast::ForSource::Elements { .. } | ast::ForSource::Table { .. } => {
                let why = self.m.for_refusals.get(o).copied();
                return Err(self.unsupported(why.unwrap_or("this `for` over an array"), o));
            }
        };
        if self.item.is_some() {
            return Err(self.unsupported("a nested `for` over a pool", o));
        }
        // A walk whose body waits keeps its cursor in its owner's bytes
        // across each wait, and visits only the members live at its entry,
        // every group's found at once (patterns.md Errata 256).
        let snaps = self.walk_snaps(o, &groups)?;
        if index.is_some() && snaps.is_some() {
            return Err(self.unsupported("a `for (i, a)` over a pool whose body waits", o));
        }
        // A protocol's walk: each conforming group's loop in turn, the
        // body lowered once for each (patterns.md F1, Errata 39); a
        // `break` in any of them leaves the walk at the last one's end.
        self.walk_breaks.push(Vec::new());
        let mut end = None;
        for (i, &group) in groups.iter().enumerate() {
            let snap = snaps.as_ref().map(|s| s[i]);
            match self.for_group(o, (item.slot.0, index), group, body, snap) {
                Ok(done) => end = Some(done),
                Err(e) => {
                    self.walk_breaks.pop();
                    return Err(e);
                }
            }
        }
        let breaks = self.walk_breaks.pop().unwrap_or_default();
        if let Some(end) = end {
            for b in breaks {
                self.blocks[b].term = Term::Goto(end);
            }
        }
        Ok(())
    }

    /// The slot groups of `kinds` that a walk from the code being lowered
    /// visits, in walk order (ldh-interp sets.rs): those its scenes hold. A
    /// group held by some of the scenes the code can run in and not others
    /// sits on another scene's bytes in those, so it is refused by name.
    pub(crate) fn walk_groups(
        &self,
        kinds: &[usize],
        o: &Origin,
    ) -> Result<Vec<usize>, LowerError> {
        let mut out = Vec::new();
        for (gi, g) in self.statics.groups.iter().enumerate() {
            if kinds.contains(&g.kind) && self.walked(gi, o)? {
                out.push(gi);
            }
        }
        Ok(out)
    }

    /// Pool `pid`'s slot group, if a walk over the pool from the code
    /// being lowered visits it (walked): none for a pool no code spawns
    /// into, which is always empty (review rv131 F4), or one no scene the
    /// code runs in holds, whose bytes there are another scene's and whose
    /// pool the interpreter has emptied (review rv135 F1).
    pub(crate) fn pool_walk(
        &self,
        pid: ast::PoolId,
        o: &Origin,
    ) -> Result<Option<usize>, LowerError> {
        match self.statics.pool_group(pid) {
            Some(gi) if self.walked(gi, o)? => Ok(Some(gi)),
            _ => Ok(None),
        }
    }

    /// Whether a walk from the code being lowered visits slot group `gi`:
    /// yes when every scene the code can run in holds it, no when none
    /// does (there its bytes are another scene's); refused by name when
    /// only some do. Yes while the scenes are unknown (routines.rs).
    fn walked(&self, gi: usize, o: &Origin) -> Result<bool, LowerError> {
        let Some(scenes) = &self.run_scenes else {
            return Ok(true);
        };
        let g = &self.statics.groups[gi];
        let held = scenes.iter().filter(|s| g.scenes.contains(s)).count();
        if held == 0 {
            return Ok(false);
        }
        if held < scenes.len() {
            return Err(self.unsupported(
                "a walk over a group some of the code's scenes hold and others do not",
                o,
            ));
        }
        Ok(true)
    }

    /// The snapshot of a walk over `groups` whose body waits, in the
    /// owner's bytes (repeats.rs ▸ WalkBytes), taken here: each group's
    /// start; None for a walk whose body never waits.
    fn walk_snaps(&mut self, o: &Origin, groups: &[usize]) -> Result<Option<Vec<u16>>, LowerError> {
        let Some(w) = self.statics.repeats(self.owner).walks.get(o).copied() else {
            return Ok(None);
        };
        if self.framed() {
            return Err(self.unsupported("a wait in a `for` body in a task", o));
        }
        let mut at = w.snap;
        let mut out = Vec::new();
        for &group in groups {
            out.push(at);
            self.op(o, Op::ForSnap { group, at });
            at += self.statics.groups[group].capacity;
        }
        if at > w.snap + w.snap_len {
            return Err(LowerError::Internal(format!(
                "{}: a walk's snapshot past its bytes",
                self.m.at(o)
            )));
        }
        Ok(Some(out))
    }

    /// F1 over slot group `group`, `item` (a local slot) naming each slot;
    /// with `snap`, a walk whose body waits (walk_snaps).
    pub(crate) fn for_group(
        &mut self,
        o: &Origin,
        (item, index): (u32, Option<&ast::Binder>),
        group: usize,
        body: &ast::Block,
        snap: Option<u16>,
    ) -> Result<BlockId, LowerError> {
        let kind = self.statics.groups[group].kind;
        let b = self.new_block(o);
        let done = self.new_block(o);
        let head = self.here(o);
        self.finish(
            o,
            Term::ForPool {
                group,
                body: b,
                done,
                snap,
            },
        );
        let park = snap.and_then(|_| {
            self.statics
                .repeats(self.owner)
                .walks
                .get(o)
                .map(|w| w.park)
        });
        let outer_park = std::mem::replace(&mut self.walk_park, park);
        self.item = Some((item, kind));
        self.rebase_trail_locals(true);
        self.for_head = Some(head);
        self.enter(b);
        self.item_gen = self.stamp_item(o)?;
        if let Some(ix) = index {
            self.bind_slot_index(o, ix, b, done)?;
        }
        self.loops.push(LoopExits::For {
            group,
            body: b,
            done,
        });
        let lowered = self.block(body);
        self.loops.pop();
        self.walk_park = outer_park;
        lowered?;
        if self.reached() {
            self.finish(
                o,
                Term::ForNext {
                    group,
                    body: b,
                    done,
                },
            );
        }
        self.item = None;
        self.rebase_trail_locals(false);
        self.item_gen = None;
        self.for_head = None;
        self.enter(done);
        Ok(done)
    }

    /// `i` of `for (i, a) in pool`, at the head of the body: the slot's
    /// number, a `u8` (a pool has at most 256 slots), in the frame's cell
    /// in a proc or fn, else a temporary the body reads as a local.
    fn bind_slot_index(
        &mut self,
        o: &Origin,
        ix: &ast::Binder,
        body: BlockId,
        done: BlockId,
    ) -> Result<(), LowerError> {
        let dst = if self.framed() {
            match self.frame_local(ix.slot, o)?.as_slice() {
                [one] => one.clone(),
                _ => return Err(self.unsupported("a pool's slot number in this frame", o)),
            }
        } else {
            let t = self.temp_of(ldh_tables::Scalar::U8, o)?;
            self.locals.insert(ix.slot.0, t.clone());
            t
        };
        self.op(o, Op::ForIndex { dst, body, done });
        Ok(())
    }

    /// `break` or `continue`: a jump to the innermost loop's exit or
    /// head, ending the `suspend others` bodies it leaves.
    pub(crate) fn break_stmt(&mut self, o: &Origin, is_break: bool) -> Result<(), LowerError> {
        let Some(&inner) = self.loops.last() else {
            return Err(self.unsupported("`break` outside a loop", o));
        };
        if let Some(LoopExits::Plain { jumped, .. }) = self.loops.last_mut() {
            *jumped = true;
        }
        // The races and pars inside the loop are left first, their
        // `finally` bodies run, and the jump runs at the turn of the
        // trail around the outermost (finals.rs).
        let depth = self.loops.len();
        let from = self.in_race.iter().position(|r| r.loops >= depth);
        let back = self.cur_trail;
        if let Some(from) = from {
            if !matches!(inner, LoopExits::Plain { .. }) {
                return Err(self.unsupported("a `break` or `continue` out of a `race`", o));
            }
            self.leave_races(o, from, false)?;
        }
        // Leaving a `suspend others` body ends its suspension at the
        // statement (04 §5, Revision 48), innermost first.
        let left: Vec<usize> = self
            .suspends
            .iter()
            .rev()
            .filter(|&&(_, loops)| loops >= depth)
            .map(|&(site, _)| site)
            .collect();
        for site in left {
            self.op(o, Op::SuspendClear(site));
        }
        if let Some(from) = from {
            let trail = self.in_race[from].parent;
            self.rejoin_to(o, trail)?;
        }
        let out = self.jump_out(o, inner, is_break);
        self.cur_trail = back;
        out
    }

    fn jump_out(&mut self, o: &Origin, inner: LoopExits, is_break: bool) -> Result<(), LowerError> {
        match inner {
            LoopExits::Plain { head, exit, .. } => {
                self.finish(o, Term::Goto(if is_break { exit } else { head }))
            }
            LoopExits::For { group, body, done } if !is_break => {
                self.finish(o, Term::ForNext { group, body, done })
            }
            LoopExits::For { done, .. } => {
                self.op(o, Op::LeaveFor);
                let at = self.here(o);
                self.finish(o, Term::Goto(done));
                if let Some(breaks) = self.walk_breaks.last_mut() {
                    breaks.push(at);
                }
            }
        }
        Ok(())
    }
}
