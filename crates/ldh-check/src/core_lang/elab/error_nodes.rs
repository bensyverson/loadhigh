//! Error nodes (design part 12 ▸ The typed AST, Revision 65): what the
//! elaborator puts in the tree where typing failed, so every program that
//! parses has a tree, and how a place whose type failed is met: poison,
//! judged against nothing (part 12 ▸ Unknown is poison).

use ldh_ir::ast::{Origin, Type};

use super::super::tree::{Expr, ExprKind};
use super::{Elab, Reported, Val, stmts};

impl<'a> Elab<'a, '_> {
    /// `e` meeting a place whose type failed (Revision 65): typed alone,
    /// so its own faults are reported and the side tables filled, unless
    /// only its place could type it (a `.member`, a tuple, a list, `none`),
    /// and then Unknown, judged against nothing; `rand(a, b)` has its
    /// bounds judged (stmts.rs ▸ judged_alone).
    #[inline(never)]
    pub(super) fn against_error(&mut self, e: &Expr<'a>) -> Val {
        if !needs_its_place(e) {
            self.judged_alone(e);
        }
        Val::unknown(e.origin, stmts::refused_type())
    }

    /// Whether `e` constructs the type written `written`, which failed
    /// (`Playfield(x: 1)` for a `Playfield` of a module ldh-std does not
    /// embed): such a call depends on the failed type, as `none` does, so
    /// only its arguments are judged, each for its own faults, and the
    /// declaration's report is the fault's one (review rv77b F4).
    pub(super) fn constructs_failed_type(&mut self, e: &Expr<'a>, written: &str) -> bool {
        use super::super::tree::Callee;
        let ExprKind::Call(c) = &e.kind else {
            return false;
        };
        let Callee::Expr(f) = &c.callee else {
            return false;
        };
        if !matches!(f.kind, ExprKind::Name(n) if n == written.trim()) {
            return false;
        }
        self.drop_args(c);
        true
    }

    /// An Error expression at `origin`, where typing failed after `_why`
    /// (part 12 ▸ The typed AST, Revision 65): its type is Error, poison
    /// to every reader. A quiet pass's counts nothing: its tree is dropped.
    pub fn error_expr(&mut self, origin: Origin, why: Reported) -> ldh_ir::ast::Expr {
        self.error_expr_of(origin, Type::Error, why)
    }

    /// An Error expression whose type its form gives whatever failed
    /// inside it (a cast's target), as [`Self::error_expr`].
    pub fn error_expr_of(&mut self, origin: Origin, ty: Type, _why: Reported) -> ldh_ir::ast::Expr {
        if !self.quiet {
            self.errors += 1;
        }
        ldh_ir::ast::Expr {
            ty,
            origin,
            kind: ldh_ir::ast::ExprKind::Error,
        }
    }

    /// An Error statement at `origin`, as [`Self::error_expr`].
    pub fn error_stmt(&mut self, origin: Origin, _why: Reported) -> ldh_ir::ast::Stmt {
        if !self.quiet {
            self.errors += 1;
        }
        ldh_ir::ast::Stmt {
            origin,
            kind: ldh_ir::ast::StmtKind::Error,
        }
    }

    /// An Error type, for a written type that names nothing or failed, as
    /// [`Self::error_expr`].
    pub fn error_type(&mut self, _why: Reported) -> Type {
        if !self.quiet {
            self.errors += 1;
        }
        Type::Error
    }
}

/// Whether only its place could type `e`: a `.member`, a tuple, a list, an
/// array rule, `none`.
pub(super) fn needs_its_place(e: &Expr<'_>) -> bool {
    matches!(
        e.kind,
        ExprKind::Member(_)
            | ExprKind::Tuple(_)
            | ExprKind::List(_)
            | ExprKind::Rule { .. }
            | ExprKind::Lit(ldh_syntax::ast::LitKind::None, _)
    )
}
