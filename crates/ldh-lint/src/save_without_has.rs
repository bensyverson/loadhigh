//! L-SAVE-WITHOUT-HAS (08 ▸ Lint catalog; rpg/S:274): a `restore(n)`
//! whose result is dropped, with no `has_save(n)` test around it.
//!
//! Reach: a `restore` call that is a whole statement in a scene's own code
//! (its script and handlers), at any depth. It is guarded when an
//! enclosing `if` or `while` condition, or an earlier `guard` in an
//! enclosing block, calls `has_save` with the same slot as written. A
//! `restore` whose result is used (`if restore(0)`, `let ok = restore(0)`)
//! checks it, and is not flagged. An actor's or a callable's `restore` is
//! not judged: 08's wording names the scene.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Arg, Builtin, Call, Callee, Clause, Expr, ExprKind, Stmt, StmtKind};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

/// The slots `has_save` is called with in an expression, as written.
struct HasSave<'a, 'c> {
    cx: &'c Ctx<'a>,
    slots: Vec<String>,
}

impl<'a> Visit<'a> for HasSave<'a, '_> {
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Call(c) = &e.kind
            && c.callee == Callee::Builtin(Builtin::HasSave)
            && let Some(slot) = slot(self.cx, c)
        {
            self.slots.push(slot);
        }
    }
}

fn slot(cx: &Ctx<'_>, c: &Call) -> Option<String> {
    match c.args.first()? {
        Arg::Value(e) => Some(cx.text(e.origin).trim().to_owned()),
        Arg::Inout(_) => None,
    }
}

struct Scan<'a, 'c> {
    cx: &'c Ctx<'a>,
    /// The slots a `guard` has tested, per open block.
    blocks: Vec<Vec<String>>,
    /// The slots an enclosing `if` or `while` tests, per statement.
    stmts: Vec<Vec<String>>,
    unguarded: Vec<(&'a Stmt, String)>,
}

impl Scan<'_, '_> {
    fn tested(&self, exprs: &[&Expr]) -> Vec<String> {
        let mut h = HasSave {
            cx: self.cx,
            slots: Vec::new(),
        };
        for e in exprs {
            walk::expr(e, &mut h);
        }
        h.slots
    }
}

fn clause_exprs(cs: &[Clause]) -> Vec<&Expr> {
    cs.iter()
        .map(|c| match c {
            Clause::Test(e) | Clause::Let { value: e, .. } => e,
        })
        .collect()
}

impl<'a> Visit<'a> for Scan<'a, '_> {
    fn open(&mut self) {
        self.blocks.push(Vec::new());
    }

    fn close(&mut self) {
        self.blocks.pop();
    }

    fn enter(&mut self, s: &'a Stmt) {
        let slots = match &s.kind {
            StmtKind::If { clauses, .. } => self.tested(&clause_exprs(clauses)),
            StmtKind::While { cond, .. } => self.tested(&[cond]),
            StmtKind::Guard { clauses, .. } => {
                let slots = self.tested(&clause_exprs(clauses));
                if let Some(b) = self.blocks.last_mut() {
                    b.extend(slots);
                }
                Vec::new()
            }
            StmtKind::Call(c) if c.callee == Callee::Builtin(Builtin::Restore) => {
                if let Some(n) = slot(self.cx, c) {
                    let guarded = self
                        .blocks
                        .iter()
                        .chain(&self.stmts)
                        .flatten()
                        .any(|g| *g == n);
                    if !guarded {
                        self.unguarded.push((s, n));
                    }
                }
                Vec::new()
            }
            _ => Vec::new(),
        };
        self.stmts.push(slots);
    }

    fn leave(&mut self, _s: &'a Stmt) {
        self.stmts.pop();
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let Owner::Scene(id) = u.owner else {
            continue;
        };
        let mut scan = Scan {
            cx,
            blocks: Vec::new(),
            stmts: Vec::new(),
            unguarded: Vec::new(),
        };
        walk::unit(&u, &mut scan);
        let scene = &cx.typed.scenes[id.0 as usize].name;
        for (s, n) in scan.unguarded {
            if !cx.own(s.origin) {
                continue;
            }
            let line = cx.line(s.origin).to_string();
            let d = cx
                .diag(
                    Code::SaveWithoutHas,
                    s.origin,
                    &[("slot", &n), ("scene", scene), ("line", &line)],
                )
                .with_item(u.label.clone());
            // Restoring only a slot that holds a save: on a fresh cartridge
            // the vars keep their starts, so a suggestion (diagnostics
            // audit ▸ Part 1).
            let d = ldh_check::insertion::enclosed(
                d,
                cx.parse(s.origin),
                s.origin.span.start as usize,
                &format!("if has_save({n})"),
            );
            out.push(d);
        }
    }
    out
}
