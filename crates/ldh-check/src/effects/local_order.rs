//! The order of the walk: how a visit queues a node's children, with the
//! position a call there takes and whether it runs only conditionally
//! within its statement (site.rs ▸ Site), and the arguments of `any` and
//! `all`, whose predicate runs once per live actor.

use ldh_syntax::ast::{Arg, Node};
use ldh_syntax::{NodeKind, TokenKind};

use super::{Frame, Step, Walker};
use crate::effects::site::CallPos;
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Walker<'_, 'a> {
    /// Queues child `c` of the node being visited at position `pos`.
    pub(super) fn queue(&mut self, c: Node<'a>, pos: CallPos, cond: bool) {
        let it = self.cur.it;
        self.queue_in(c, pos, cond, it);
    }

    /// [`Walker::queue`], where `it` names predicate `it` (scope.rs).
    fn queue_in(&mut self, c: Node<'a>, pos: CallPos, cond: bool, it: Option<usize>) {
        let pos = if c.kind() == NodeKind::Block {
            CallPos::Whole
        } else {
            pos
        };
        let cond = self.cur.cond || cond;
        self.queued.push(Step::Visit(
            c,
            Frame {
                pos,
                cond,
                it,
                head: false,
                ..self.cur
            },
        ));
    }

    pub(super) fn children(&mut self, n: Node<'a>, pos: CallPos) {
        use NodeKind as N;
        // The children from this one on run when, or as often as, the
        // statement does not: a condition evaluated each iteration or tick
        // (`while`, `wait until`), a match arm, an if-expression's
        // branches (its condition always runs), and the right operand of
        // `&&` or `||` (the left always runs). `wait N` reads N once (04
        // §3).
        let cond_from = match n.kind() {
            N::WhileStmt | N::Arm => Some(0),
            N::WaitStmt if n.tokens().any(|t| t.text(n.source) == "until") => Some(0),
            // A test's `expect within N: E` and `hold b until E within N`
            // test `E` each tick until it holds (callables.rs ▸
            // check_tests).
            N::TestStmt if n.has_word("within") || n.has_word("until") => Some(0),
            N::IfExpr => Some(1),
            N::BinExpr if n.has_token(TokenKind::AmpAmp) || n.has_token(TokenKind::PipePipe) => {
                Some(1)
            }
            _ => None,
        };
        // A spawn's arguments: a full pool fails the spawn at the statement
        // (04 ▸ 3), and whether they are evaluated then is not designed
        // (question 414).
        let spawn = matches!(n.kind(), N::SpawnStmt | N::SpawnExpr);
        let last = n.children().count().saturating_sub(1);
        let mut past_block = false;
        for (i, c) in n.children().enumerate() {
            let cond = cond_from.is_some_and(|k| i >= k) || spawn && c.kind() == N::Args;
            let p = match n.kind() {
                N::Block => CallPos::Whole,
                // The arm's expression, after its pattern and guard.
                N::Arm if i == last && i > 0 => CallPos::Arm,
                _ => pos,
            };
            // Past an if statement's first block, a condition is an `else
            // if`'s, evaluated only when the branches before it fail; past
            // a condition's first clause, a clause is evaluated only when
            // those before it hold (an `if`'s or a guard's chain).
            let chained = i > 0 && c.kind() != N::Block;
            let else_if = matches!(n.kind(), N::IfStmt | N::GuardStmt) && (past_block || chained);
            past_block |= c.kind() == N::Block;
            self.queue(c, p, cond || else_if);
        }
    }

    /// The arguments of `any(pool, predicate)` or `all(…)`: the pool once,
    /// then the predicate once per live actor, stopping early, and never
    /// for an empty pool (05 ▸ core), with `it` naming the actor.
    pub(super) fn predicate(&mut self, call: Node<'a>) {
        let Some(args) = call.child(NodeKind::Args) else {
            return;
        };
        let mut it = None;
        for (i, a) in args.children().enumerate() {
            if i == 0 {
                let ty = self.element_ty(a);
                let origin = Arg::cast(a)
                    .and_then(|a| a.value())
                    .and_then(|e| self.scope.origin(e.syntax()));
                it = Some(self.scope.open_it(ty, origin));
                self.queue(a, CallPos::Inner, false);
            } else {
                self.queue_in(a, CallPos::Inner, true, it);
            }
        }
    }

    /// The element type of the pool, protocol or array argument `a`.
    fn element_ty(&self, a: Node<'_>) -> Ty {
        let Some(e) = Arg::cast(a).and_then(|a| a.value()).map(|e| e.syntax()) else {
            return Ty::Unknown;
        };
        let name = e.words().next().map_or("", |w| w.text);
        match (self.scope.ty(e), self.resolution(e)) {
            (Ty::Array(t, _) | Ty::Ring(t, _), _) => *t,
            (_, Some(Resolution::Item(Def::Pool))) => self
                .program
                .symbols
                .pools
                .get(name)
                .map_or(Ty::Unknown, |p| Ty::Kind(p.kind.to_owned())),
            (_, Some(Resolution::Item(Def::Protocol))) => Ty::Protocol(name.to_owned()),
            (_, Some(Resolution::Item(Def::Kind))) => Ty::Kind(name.to_owned()),
            _ => Ty::Unknown,
        }
    }
}
