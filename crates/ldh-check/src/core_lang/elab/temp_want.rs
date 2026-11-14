//! The hidden local an effectful right side runs into (part 12 ▸ The sugar
//! table, the effectful-right-side row: `xs[i] = rand(0, 300)` and
//! `score |= rand(0, 300)` are `let %t = rand(0, 300)` then the write) is
//! typed by the write it feeds, as the value it stands for is: `rand(a, b)`
//! takes its type from its place, or from its operator's partner, the
//! place read (▸ Typing, judge 2), and a shift's count is any unsigned
//! integer, not the shifted place's type. A chain write (`top?.w =
//! rand(0, 300)`, the chain-write row) feeds the write inside its `if`,
//! whose place is read through the clauses' hidden locals. With no such
//! write it stays untyped.

use ldh_ir::ast::{Sugar, Type};
use ldh_syntax::ast::BinOp as SOp;

use super::super::stmt::{Clause, PatternKind, Stmt, StmtKind};
use super::super::tree::{Expr, ExprKind, Temp};
use super::operands::needs_context;
use super::place::Access;
use super::{Elab, Site, Want};

impl<'a> Elab<'a, '_> {
    /// The `want` of `s`'s hidden local, when `s` is `let %t = e` with an
    /// `e` that cannot be typed alone and `next` the write that reads `%t`
    /// as its whole value or as an operator's right side, or a chain write
    /// holding that write.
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
        if !needs_context(v) {
            return None;
        }
        let next = next?;
        let quiet = std::mem::replace(&mut self.quiet, true);
        let want = match &next.kind {
            StmtKind::If { branches, .. } if next.origin.sugar == Some(Sugar::ChainWrite) => {
                match branches.as_slice() {
                    [b] => self.chain_write_want(t, &b.clauses, b.block.stmts.first()),
                    _ => None,
                }
            }
            _ => self.write_want(t, next),
        };
        self.quiet = quiet;
        Some((t, want?))
    }

    /// The want of hidden local `t` that write `w` reads, quietly: its
    /// place's type where `t` is the whole value or an operator's right
    /// side, an unsigned integer where it is a shift's count.
    fn write_want(&mut self, t: Temp, w: &Stmt<'a>) -> Option<Want> {
        let StmtKind::Assign { place, value } = &w.kind else {
            return None;
        };
        let reads = |e: &Expr<'_>| matches!(e.kind, ExprKind::Temp(u) if u == t);
        if let ExprKind::Binary(op @ (SOp::Shl | SOp::Shr), l, r) = &value.kind
            && reads(r)
        {
            let at = self.at(value, *op, l, r);
            return Some(Want::Unsigned(Site::shift_count(&at.text)));
        }
        let read = self.place(place, Access::Read).ok()?;
        let site = match &value.kind {
            _ if reads(value) => Site::named(
                super::stmts::place_kind(&read),
                self.text(place.origin),
                w.origin.span,
            ),
            ExprKind::Binary(op, l, r) if reads(r) => {
                let at = self.at(value, *op, l, r);
                Site::operand(&at.text, at.misuse())
            }
            _ => return None,
        };
        Some(Want::Exactly(read.ty, site))
    }

    /// The want of hidden local `t` that `inner`, the write inside a chain
    /// write whose clauses are `clauses`, reads: each clause's hidden local
    /// is bound, quietly, to its value made plain, as the `if` binds it, so
    /// the place reads through them, then unbound.
    fn chain_write_want(
        &mut self,
        t: Temp,
        clauses: &[Clause<'a>],
        inner: Option<&Stmt<'a>>,
    ) -> Option<Want> {
        let saved = (self.frame.locals.clone(), self.frame.decl_locals.clone());
        let mut bound = true;
        for c in clauses {
            let Clause::Let {
                pattern,
                value: Some(v),
                origin,
                ..
            } = c
            else {
                bound = false;
                break;
            };
            let (PatternKind::Temp(x), Ok(e)) = (&pattern.kind, self.checked_synth(v)) else {
                bound = false;
                break;
            };
            let ty = match e.ty {
                Type::Optional(inner) => *inner,
                ty => ty,
            };
            if self.declare_temp(*x, ty, *origin).is_err() {
                bound = false;
                break;
            }
        }
        let want = match (bound, inner) {
            (true, Some(w)) => self.write_want(t, w),
            _ => None,
        };
        (self.frame.locals, self.frame.decl_locals) = saved;
        want
    }

    /// `e` synthesized and settled to a typed value.
    fn checked_synth(&mut self, e: &Expr<'a>) -> Result<ldh_ir::ast::Expr, super::Reported> {
        let v = self.synth(e);
        self.typed(v)
    }

    /// The want [`Self::temp_want`] found for the hidden local `p` binds.
    pub(super) fn temp_want_of(&self, p: &super::super::stmt::Pattern<'a>) -> Option<Want> {
        match (&p.kind, &self.temp_want) {
            (PatternKind::Temp(t), Some((u, want))) if t == u => Some(want.clone()),
            _ => None,
        }
    }
}
