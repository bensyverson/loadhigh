//! The hidden local an effectful right side runs into (part 12 ▸ The sugar
//! table, the effectful-right-side row: `xs[i] = rand(0, 300)` and
//! `score |= rand(0, 300)` are `let %t = rand(0, 300)` then the write) is
//! typed by the write it feeds, as the value it stands for is: `rand(a, b)`
//! takes its type from its place, or from its operator's partner, the
//! place read (▸ Typing, judge 2). With no such write it stays untyped.

use super::super::stmt::{PatternKind, Stmt, StmtKind};
use super::super::tree::{Expr, ExprKind, Temp};
use super::operands::needs_context;
use super::place::Access;
use super::{Elab, Site, Want};

impl<'a> Elab<'a, '_> {
    /// The `want` of `s`'s hidden local, when `s` is `let %t = e` with an
    /// `e` that cannot be typed alone and `next` the write that reads `%t`
    /// as its whole value or as an operator's right side.
    pub(super) fn temp_want(
        &mut self,
        s: &Stmt<'a>,
        next: Option<&Stmt<'a>>,
    ) -> Option<(Temp, Want)> {
        let StmtKind::Let {
            pattern,
            ty: None,
            value: Some(v),
            ..
        } = &s.kind
        else {
            return None;
        };
        let PatternKind::Temp(t) = pattern.kind else {
            return None;
        };
        let Some(StmtKind::Assign { place, value }) = next.map(|n| &n.kind) else {
            return None;
        };
        if !needs_context(v) {
            return None;
        }
        let quiet = std::mem::replace(&mut self.quiet, true);
        let read = self.place(place, Access::Read);
        self.quiet = quiet;
        let read = read.ok()?;
        let reads = |e: &Expr<'_>| matches!(e.kind, ExprKind::Temp(u) if u == t);
        let site = match &value.kind {
            _ if reads(value) => {
                let at = next.map_or(s.origin, |n| n.origin);
                Site::named(
                    super::stmts::place_kind(&read),
                    self.text(place.origin),
                    at.span,
                )
            }
            ExprKind::Binary(op, l, r) if reads(r) => {
                let at = self.at(value, *op, l, r);
                Site::operand(&at.text, at.misuse())
            }
            _ => return None,
        };
        Some((t, Want::Exactly(read.ty, site)))
    }

    /// The want [`Self::temp_want`] found for the hidden local `p` binds.
    pub(super) fn temp_want_of(&self, p: &super::super::stmt::Pattern<'a>) -> Option<Want> {
        match (&p.kind, &self.temp_want) {
            (PatternKind::Temp(t), Some((u, want))) if t == u => Some(want.clone()),
            _ => None,
        }
    }
}
