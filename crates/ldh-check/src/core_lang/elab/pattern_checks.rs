//! The rules on a pattern's shape (pattern_rules.rs), run where the
//! elaborator decides the type the pattern matches (design part 12 ▸
//! Where the checks no judge owns live): each arm of a `match` against its
//! scrutinee, with the match's exhaustiveness; an `if let` or `guard let`
//! clause against the optional's value; a `let` against its value, with
//! D-LET-REFUTABLE; a `for` against its element. They read the CST node
//! the Core node stands for (moved_checks.rs ▸ cst_node).

use ldh_ir::ast::{Origin, Type};
use ldh_syntax::ast::{LetStmt, MatchStmt, Pattern as CstPattern};

use crate::pattern_rules::{PatternAt, Rules};
use crate::ty::Ty;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// The pattern rules on the pattern at `origin`, matched against a
    /// value of type `ty` (None: Unknown) at `at`, written in a `decl`.
    #[inline(never)]
    pub(super) fn pattern_rules(
        &mut self,
        origin: Origin,
        ty: Option<&Type>,
        at: PatternAt,
        decl: &str,
    ) {
        let Some(p) = self.cst_node(origin).and_then(CstPattern::cast) else {
            return;
        };
        let ty = ty.map_or(Ty::Unknown, |t| self.decls.old(t));
        let mut rules = self.rules(origin);
        rules.pattern(p, &ty, at, decl);
        let diags = rules.diags;
        self.report_moved(diags);
    }

    /// D-MATCH-NOT-EXHAUSTIVE for the `match` at `origin`, whose scrutinee
    /// is of type `ty`.
    #[inline(never)]
    pub(super) fn exhaustive_rule(&mut self, origin: Origin, ty: &Type) {
        let Some(m) = self.cst_node(origin).and_then(MatchStmt::cast) else {
            return;
        };
        let ty = self.decls.old(ty);
        let mut rules = self.rules(origin);
        rules.exhaustive(m, &ty);
        let diags = rules.diags;
        self.report_moved(diags);
    }

    /// D-LET-REFUTABLE (and D-RESERVED-NAME) for the `let` at `origin`.
    #[inline(never)]
    pub(super) fn let_refutable_rule(&mut self, origin: Origin) {
        let Some(l) = self.cst_node(origin).and_then(LetStmt::cast) else {
            return;
        };
        let mut rules = self.rules(origin);
        rules.let_refutable(l);
        let diags = rules.diags;
        self.report_moved(diags);
    }

    /// D-LET-REFUTABLE on a `let` or destructuring `let` (match_rules.rs);
    /// its patterns are judged against their values where those are typed
    /// (stmts.rs ▸ let_stmt, destructure).
    #[inline(never)]
    pub(super) fn let_rules(&mut self, s: &super::super::stmt::Stmt<'a>) {
        if matches!(
            s.kind,
            super::super::stmt::StmtKind::Let { .. }
                | super::super::stmt::StmtKind::Destructure { .. }
        ) {
            self.let_refutable_rule(s.origin);
        }
    }

    /// The pattern rules on a `let` binder `p`, matched against its value's
    /// type `ty` (None: the value was refused, Unknown).
    #[inline(never)]
    pub(super) fn let_pattern_rules(
        &mut self,
        p: &super::super::stmt::Pattern<'a>,
        ty: Option<&Type>,
    ) {
        self.pattern_rules(p.origin, ty, PatternAt::Binding, "let");
    }

    /// The pattern rules on a `for` loop's pattern `p`, matched against its
    /// element type `item`, and a pair's first against `index` where the
    /// loop gives one (`for (i, x) in …`), as the walk judged them
    /// (loop_binders.rs before 8086af14). None: the iterable was refused.
    #[inline(never)]
    pub(super) fn for_pattern_rules(
        &mut self,
        p: &super::super::stmt::Pattern<'a>,
        index: Option<&Type>,
        item: Option<&Type>,
    ) {
        use super::super::stmt::PatternKind;
        match (&p.kind, index) {
            (PatternKind::Tuple(subs), Some(ix)) if subs.len() == 2 => {
                self.pattern_rules(subs[0].origin, Some(ix), PatternAt::Binding, "for");
                self.pattern_rules(subs[1].origin, item, PatternAt::Binding, "for");
            }
            (PatternKind::Tuple(_), _) => {
                self.pattern_rules(p.origin, None, PatternAt::Binding, "for");
            }
            _ => self.pattern_rules(p.origin, item, PatternAt::Binding, "for"),
        }
    }

    /// The pattern rules' view of the file `origin` is in.
    pub(super) fn rules(&self, origin: Origin) -> Rules<'a, '_> {
        let syms = self
            .file_syms
            .get(origin.file.0 as usize)
            .and_then(|s| s.as_deref())
            .unwrap_or(self.decls.syms);
        Rules::new(syms, &self.files[origin.file.0 as usize])
    }
}
