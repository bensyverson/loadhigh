//! Calls under `??` (the optional-chaining design ▸ P6): a proc or ring
//! call heading the chain on the left of a `??` that is a whole right-hand
//! side counts as that right-hand side (`v = b?.hist.pop() ?? 0`, `let t =
//! pick()?.target ?? self`): it runs first, then the default applies. The
//! right side runs only when the left is none, so it is a conditional
//! position, where the D-PROC-IN-EXPRESSION fix is withheld, like the right
//! of `&&`.

use ldh_syntax::ast::Node;

use super::{Frame, Step, Walker};
use crate::effects::site::CallPos;

impl<'a> Walker<'_, 'a> {
    /// `a ?? d` at position `pos`.
    pub(super) fn coalesce(&mut self, n: Node<'a>, pos: CallPos) {
        let mut operands = n.children();
        if let Some(lhs) = operands.next() {
            self.queue_link(lhs, pos == CallPos::Whole);
        }
        for rhs in operands {
            self.queue(rhs, CallPos::Inner, true);
        }
    }

    /// The children of a field, `?.` link or subscript: on the chain
    /// heading a whole right-hand side's `??`, its base continues that
    /// chain; anything else is inside the expression.
    pub(super) fn link_children(&mut self, n: Node<'a>) {
        let head = self.cur.head;
        for (i, c) in n.children().enumerate() {
            if i == 0 {
                self.queue_link(c, head);
            } else {
                self.queue(c, CallPos::Inner, false);
            }
        }
    }

    /// Queues `c`, heading such a chain when `head`, or else inside the
    /// expression.
    fn queue_link(&mut self, c: Node<'a>, head: bool) {
        if !head {
            self.queue(c, CallPos::Inner, false);
            return;
        }
        self.queued.push(Step::Visit(
            c,
            Frame {
                pos: CallPos::Whole,
                head: true,
                ..self.cur
            },
        ));
    }
}
