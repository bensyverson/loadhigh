//! The nodes where a body can wait, for the rules outside this pass that
//! end something at a wait (optional_flow.rs: a narrowed `Kind?` must be
//! tested again; rulings ▸ Forty-seventh round 14): each primitive wait
//! (a wait statement, `yield`, `cut`, `text` in a variable font, an awaited
//! built-in that waits) and each `await` of a callable whose facts say it
//! can wait (calls.rs ▸ await_waits), from the same facts the effect rules
//! read.

use std::collections::HashSet;

use ldh_syntax::NodeKind;

use super::body::Body;
use super::callables::Context;
use super::facts::Waits;
use super::local::Local;
use super::walk::preorder_depth;
use crate::program::NodeKey;

pub(crate) fn wait_nodes(
    bodies: &[Body<'_>],
    locals: &[Local<'_>],
    ctx: &Context<'_, '_>,
) -> HashSet<NodeKey> {
    let mut out = HashSet::new();
    for (b, l) in bodies.iter().zip(locals) {
        for w in &l.waits {
            out.insert(NodeKey::of(b.file, w.node));
        }
        for s in &b.stmts {
            for (d, _) in preorder_depth(s.syntax()) {
                if d.kind() == NodeKind::WaitExpr && ctx.await_waits(l, d) != Waits::Never {
                    out.insert(NodeKey::of(b.file, d));
                }
            }
        }
    }
    out
}
