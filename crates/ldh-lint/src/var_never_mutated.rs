//! L-VAR-NEVER-MUTATED (08 ▸ Lint catalog; rulings ▸ Seventh round): a
//! local `var` with an initializer that nothing writes afterward. A write
//! is an assignment to the local or into it (`x = …`, `x += …`, `x.f = …`,
//! `x[i] = …`), passing it `inout` (`&x`), a test's `set`, or a ring
//! method that changes it. The fix rewrites the `var` keyword to `let`.
//!
//! Reach: every body the author wrote (an actor's or a scene's script and
//! handlers, a callable's body, a test's), each statement nested at any
//! depth. Not judged: a destructuring `var (a, b) = …`, whose names would
//! all have to be unwritten, and a top-level `var`, which a `saved` restore,
//! a test's `set` or another file may write, and whose `let` must be a
//! constant (D-LET-NOT-CONSTANT).

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Arg, Callee, ExprKind, LocalSlot, Mutability, Name, Place, PlaceBase, Stmt, StmtKind,
};

use crate::Ctx;
use crate::walk::{self, Visit};

const VAR: &str = "var";

#[derive(Default)]
struct Scan<'a> {
    lets: Vec<&'a Stmt>,
    written: HashSet<LocalSlot>,
}

impl<'a> Visit<'a> for Scan<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Let { .. } => self.lets.push(s),
            StmtKind::Call(c) => self.ring(c),
            _ => {}
        }
    }

    fn expr(&mut self, e: &'a ldh_ir::ast::Expr) {
        if let ExprKind::Call(c) | ExprKind::ChainCall(c) = &e.kind {
            self.ring(c);
        }
    }

    fn write(&mut self, p: &'a Place) {
        if let PlaceBase::Name(Name::Local(slot)) = p.base {
            self.written.insert(slot);
        }
    }
}

impl Scan<'_> {
    /// A ring method that changes the ring writes the local it is called on.
    fn ring(&mut self, c: &ldh_ir::ast::Call) {
        let Callee::Ring(op) = c.callee else {
            return;
        };
        if !op.mutates() {
            return;
        }
        if let Some(Arg::Value(e)) = c.args.first()
            && let ExprKind::Name(Name::Local(slot)) = e.kind
        {
            self.written.insert(slot);
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let mut scan = Scan::default();
        walk::unit(&u, &mut scan);
        for s in scan.lets {
            let StmtKind::Let { binder, .. } = &s.kind else {
                continue;
            };
            let Some(local) = u.body.locals.get(binder.slot.0 as usize) else {
                continue;
            };
            let Some(name) = &local.name else {
                continue;
            };
            if local.mutability != Mutability::Var
                || scan.written.contains(&binder.slot)
                || !cx.own(s.origin)
                || s.origin.sugar.is_some()
            {
                continue;
            }
            let text = cx.text(s.origin);
            if !text.starts_with(VAR) || !text[VAR.len()..].starts_with(char::is_whitespace) {
                continue;
            }
            let start = s.origin.span.start as usize;
            let at = cx.parse(s.origin).span(start, start + VAR.len());
            let d = Diagnostic::from_catalog(Code::VarNeverMutated, at.clone(), &[("name", name)])
                .expect("08's template, filled with its holes")
                .with_item(u.label.clone())
                .with_fix(at, VAR, "let")
                .expect("a keyword's edit");
            out.push(d);
        }
    }
    out
}
