//! The statements a block's code can run, through any chain of calls:
//! the walk is ldh-ir's (`ldh_ir::reach`), shared with the checker's
//! W-KIND-NEVER-SPAWNED (question 810 (b)). An inlined proc's body runs
//! as the caller's own statements (stmts.rs ▸ call_stmt), a K1 routine's
//! in the caller's scenes (routines.rs), and a task's at its `await`
//! (tasks.rs).

use ldh_ir::ast::{self, CallableKind};

pub use ldh_ir::reach::reached_callables;
pub(crate) use ldh_ir::reach::{expr_children, stmt_roots};

/// Every statement `block` can run, as the lowering lowers them: an
/// inlined proc's and a task's body once per call site (each copy's
/// suspend site is its own bit), a K1 routine's or a `fn`'s once in all,
/// since each is lowered once (routines.rs). A routine or `fn` holds no
/// suspend site (code.rs refuses a `suspend` in one, and a `fn` is pure),
/// so nothing counted per site comes from a body entered once.
pub(crate) fn visit_reach(p: &ast::Program, block: &ast::Block, f: &mut dyn FnMut(&ast::Stmt)) {
    ldh_ir::reach::visit_reach(p, block, &per_site, f);
}

/// Whether the lowering builds a copy of `c`'s body at each call site.
fn per_site(c: &ast::CallableDecl) -> bool {
    c.kind == CallableKind::Task || crate::frames::inlined(c)
}
