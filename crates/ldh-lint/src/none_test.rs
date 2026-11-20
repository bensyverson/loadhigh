//! L-NONE-TEST (rulings ▸ Forty-eighth round 22; 08 Revision 1100):
//! comparing an optional with `none` is a legal `bool` test that unwraps
//! nothing (Seventy-sixth round 1), so `ldh check` is silent on it, and
//! `ldh lint` points at the unwrapping form.
//!
//! Reach: an `if` whose whole condition is `b != none` (or `none != b`),
//! rewritten to `if let b`; and an `if` with no `else` whose whole
//! condition is `b == none` and whose block ends by leaving (`return`,
//! `break`, `continue`, `goto`, `kill self`), rewritten to `guard let b
//! else`. `b` is an optional local or parameter: `if let` cannot unwrap a
//! field or a top-level `var` (D-UNWRAP-NOT-LOCAL). A test inside a longer
//! condition (`b != none && c`), in a `while`, or kept in a `let` has no
//! one-for-one rewrite, and is not judged. The fix is withheld where the
//! block assigns `b`, which `if let` makes a `let` (Seventy-eighth round
//! 1). Every body the author wrote, at any depth.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    BinaryOp, Block, Clause, Expr, ExprKind, KillTarget, Name, Place, PlaceBase, Stmt, StmtKind,
    Type,
};
use ldh_tables::BinOp;

use crate::Ctx;
use crate::walk::{self, Visit};

#[derive(Default)]
struct Ifs<'a> {
    found: Vec<&'a Stmt>,
}

impl<'a> Visit<'a> for Ifs<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        if matches!(s.kind, StmtKind::If { .. }) {
            self.found.push(s);
        }
    }
}

/// Whether a block assigns the name.
struct Assigns {
    name: Name,
    found: bool,
}

impl<'a> Visit<'a> for Assigns {
    fn write(&mut self, p: &'a Place) {
        if p.segs.is_empty() && p.base == PlaceBase::Name(self.name) {
            self.found = true;
        }
    }
}

fn bare(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Convert { value, .. } => bare(value),
        _ => e,
    }
}

/// `b != none` or `b == none` (either way round): the operator and `b`.
fn none_test(e: &Expr) -> Option<(BinOp, &Expr)> {
    let ExprKind::Binary {
        op: BinaryOp::Arith(op @ (BinOp::Ne | BinOp::Eq)),
        lhs,
        rhs,
        ..
    } = &e.kind
    else {
        return None;
    };
    let (lhs, rhs) = (bare(lhs), bare(rhs));
    let named = match (&lhs.kind, &rhs.kind) {
        (_, ExprKind::None) => lhs,
        (ExprKind::None, _) => rhs,
        _ => return None,
    };
    let local = matches!(named.kind, ExprKind::Name(Name::Local(_) | Name::Param(_)));
    (local && matches!(named.ty, Type::Optional(_))).then_some((*op, named))
}

fn leaves(b: &Block) -> bool {
    matches!(
        b.last().map(|s| &s.kind),
        Some(
            StmtKind::Return(_)
                | StmtKind::Break
                | StmtKind::Continue
                | StmtKind::Goto { .. }
                | StmtKind::Kill(KillTarget::SelfActor)
        )
    )
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let mut ifs = Ifs::default();
        walk::unit(&u, &mut ifs);
        for s in ifs.found {
            if let Some(d) = judge(cx, s) {
                out.push(d.with_item(u.label.clone()));
            }
        }
    }
    out
}

fn judge(cx: &Ctx<'_>, s: &Stmt) -> Option<Diagnostic> {
    let StmtKind::If {
        clauses,
        then,
        otherwise,
    } = &s.kind
    else {
        return None;
    };
    let [Clause::Test(cond)] = clauses.as_slice() else {
        return None;
    };
    let (op, named) = none_test(cond)?;
    if !cx.own(s.origin) || !cx.own(cond.origin) || s.origin.sugar.is_some() {
        return None;
    }
    let ExprKind::Name(name) = named.kind else {
        return None;
    };
    let text = cx.text(named.origin).trim();
    let mut assigns = Assigns { name, found: false };
    walk::block(then, &mut assigns);
    let at = cx.span(cond.origin);
    match op {
        BinOp::Ne => {
            let d = cx.diag(Code::NoneTest, cond.origin, &[("name", text)]);
            if assigns.found {
                return Some(d);
            }
            Some(
                d.with_fix(at, cx.text(cond.origin), format!("let {text}"))
                    .expect("a condition's edit"),
            )
        }
        _ if otherwise.is_none() && leaves(then) => {
            let d = Diagnostic::from_catalog_also(Code::NoneTest, at, &[("name", text)])
                .expect("08's second template, filled with its holes");
            if assigns.found {
                return Some(d);
            }
            let start = s.origin.span.start as usize;
            let end = cond.origin.span.end as usize;
            let head = &cx.parse(s.origin).source()[start..end];
            Some(
                d.with_fix(
                    cx.parse(s.origin).span(start, end),
                    head,
                    format!("guard let {text} else"),
                )
                .expect("a condition's edit"),
            )
        }
        _ => None,
    }
}
