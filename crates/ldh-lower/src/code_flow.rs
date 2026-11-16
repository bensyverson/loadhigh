//! Branches and loops (patterns.md §6, §7; F1 for `for` over a pool),
//! split from code.rs: the turns each join can run at, and a loop that
//! waits carrying no local across its back edge.

use ldh_check::Waits;
use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{Op, Term};

use crate::LowerError;
use crate::code::{Lower, Turn};
use crate::statics::visit;
use crate::waits;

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
        for (i, c) in clauses.iter().enumerate() {
            let ast::Clause::Test(e) = c else {
                return Err(self.unsupported("an `if let` clause", o));
            };
            let next = if i + 1 == clauses.len() {
                t
            } else {
                self.new_block(o)
            };
            self.branch(e, next, f)?;
            self.enter(next);
        }
        let before = self.turn;
        self.enter(t);
        self.block(then)?;
        let after_then = self.turn;
        if self.is_open() {
            self.finish(o, Term::Goto(join));
        }
        self.turn = before;
        if let Some(other) = otherwise {
            self.enter(f);
            self.block(other)?;
            if self.is_open() {
                self.finish(o, Term::Goto(join));
            }
        }
        self.turn = self.turn.join(after_then);
        self.enter(join);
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
            visit(body, &mut |s| {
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
        self.loops.push(Some((head, exit)));
        self.enter(b);
        self.block(body)?;
        if self.is_open() {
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
        let ast::ForSource::Pool {
            index: None,
            item,
            pool,
        } = source
        else {
            return Err(self.unsupported("this `for` (only `for k in pool`)", o));
        };
        let ast::ExprKind::Name(ast::Name::Pool(pid)) = pool.kind else {
            return Err(self.unsupported("a `for` over a pool parameter", o));
        };
        if self.item.is_some() {
            return Err(self.unsupported("a nested `for` over a pool", o));
        }
        let kind = self.m.kind_ix(self.m.p.pools[pid.index()].kind);
        let group = self.statics.pool_group(pid);
        let b = self.new_block(o);
        let done = self.new_block(o);
        let head = self.here(o);
        self.finish(
            o,
            Term::ForPool {
                group,
                body: b,
                done,
            },
        );
        self.item = Some((item.slot.0, kind));
        self.for_head = Some(head);
        self.enter(b);
        self.loops.push(None);
        let lowered = self.block(body);
        self.loops.pop();
        lowered?;
        if self.is_open() {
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
        self.for_head = None;
        self.enter(done);
        Ok(())
    }

    /// `break` or `continue`: a jump to the innermost loop's exit or
    /// head, ending the `suspend others` bodies it leaves.
    pub(crate) fn break_stmt(&mut self, o: &Origin, is_break: bool) -> Result<(), LowerError> {
        let Some(&inner) = self.loops.last() else {
            return Err(self.unsupported("`break` outside a loop", o));
        };
        let Some((head, exit)) = inner else {
            return Err(self.unsupported("a `break` or `continue` in a `for` body", o));
        };
        if self
            .in_race
            .last()
            .is_some_and(|(d, _)| self.loops.len() <= *d)
        {
            return Err(self.unsupported("a `break` or `continue` out of a `race`", o));
        }
        let to = if is_break { exit } else { head };
        // Leaving a `suspend others` body ends its suspension at the
        // statement (04 §5, Revision 48), innermost first.
        let depth = self.loops.len();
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
        self.finish(o, Term::Goto(to));
        Ok(())
    }
}
