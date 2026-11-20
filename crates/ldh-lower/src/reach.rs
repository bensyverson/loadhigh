//! The statements a block's code can run, through any chain of calls:
//! the walk is ldh-ir's (`ldh_ir::reach`), shared with the checker's
//! W-KIND-NEVER-SPAWNED (question 810 (b)). An inlined proc's body runs
//! as the caller's own statements (stmts.rs ▸ call_stmt), as is a placed
//! proc's (placed.rs), a K1 routine's
//! in the caller's scenes (routines.rs), and a task's at its `await`
//! (tasks.rs).

use ldh_ir::ast::{self, CallableKind};

pub use ldh_ir::reach::reached_callables;
pub(crate) use ldh_ir::reach::{expr_children, stmt_roots};

/// Every statement `block` can run, as the lowering lowers them: an
/// inlined or placed proc's and a task's body once per call site (each copy's
/// suspend site is its own bit), a K1 routine's or a `fn`'s once in all,
/// since each is lowered once (routines.rs). A routine or `fn` holds no
/// suspend site (code.rs refuses a `suspend` in one, and a `fn` is pure),
/// so nothing counted per site comes from a body entered once.
pub(crate) fn visit_reach(
    m: &crate::model::Model<'_>,
    block: &ast::Block,
    f: &mut dyn FnMut(&ast::Stmt),
) {
    let p = m.p;
    // A callee is a callable of this program, found by address.
    let per_site = |c: &ast::CallableDecl| {
        c.kind == CallableKind::Task
            || crate::frames::inlined(c)
            || p.callables
                .iter()
                .position(|d| std::ptr::eq(d, c))
                .is_some_and(|id| m.placed[id])
    };
    ldh_ir::reach::visit_reach(p, block, &per_site, f);
}
