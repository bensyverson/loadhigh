//! L-DIVIDE-IN-LOOP (08 ▸ Lint catalog; cost, 06): `/` or `%` by a value
//! that is not a constant is a software loop on the SM83, in every tick of
//! an `every frame` handler and in every round of a loop.
//!
//! Reach: each division or remainder in the body or guard of an actor's
//! or a scene's `every frame` handler, at the operation (a compound `/=`
//! or `%=` included); and, in any other body (a `proc`, `fn` or task, a
//! script, a handler), each one inside a `while`, `repeat` or `for` whose
//! body never waits, which runs all its rounds in one tick (08 Revision
//! 1880). The divisor is constant when it is a literal, a top-level `let`,
//! or a conversion of one. Not followed: a callable the handler or the
//! loop calls, which may be called from elsewhere too; a loop that waits
//! (a script's `loop` with a `wait`), which runs one round a tick at most
//! and which 08's row does not name.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{BinaryOp, Expr, ExprKind, Mutability, Name, Stmt, StmtKind, Trigger};
use ldh_tables::BinOp;

use crate::Ctx;
use crate::walk::{self, Visit};

struct Divisions<'a, 'c> {
    cx: &'c Ctx<'a>,
    /// Whether the unit is an `every frame` handler, where every division
    /// counts, in a loop or not.
    every_frame: bool,
    found: Vec<(&'a Expr, &'a Expr)>,
    /// What the loops being walked hold so far, innermost last; empty
    /// outside every loop.
    loops: Vec<Round<'a>>,
}

/// One loop's divisions, and whether its body can wait.
#[derive(Default)]
struct Round<'a> {
    found: Vec<(&'a Expr, &'a Expr)>,
    waits: bool,
}

fn is_loop(s: &Stmt) -> bool {
    matches!(
        s.kind,
        StmtKind::While { .. } | StmtKind::Repeat { .. } | StmtKind::For { .. }
    )
}

impl Divisions<'_, '_> {
    fn constant(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Const(_) => true,
            ExprKind::Convert { value, .. } | ExprKind::Unary { operand: value, .. } => {
                self.constant(value)
            }
            ExprKind::Name(Name::Global(g)) => self
                .cx
                .typed
                .globals
                .get(g.0 as usize)
                .is_some_and(|g| g.mutability == Mutability::Let),
            _ => false,
        }
    }
}

impl<'a> Visit<'a> for Divisions<'a, '_> {
    fn enter(&mut self, s: &'a Stmt) {
        if is_loop(s) {
            self.loops.push(Round::default());
        }
        // A statement that can wait ends the tick for every loop it is in,
        // so none of them runs its rounds in one.
        if matches!(
            s.kind,
            StmtKind::Wait(_)
                | StmtKind::Await(_)
                | StmtKind::Cut { .. }
                | StmtKind::Race { .. }
                | StmtKind::Par { .. }
        ) {
            self.loops.iter_mut().for_each(|r| r.waits = true);
        }
    }

    fn leave(&mut self, s: &'a Stmt) {
        if is_loop(s)
            && let Some(r) = self.loops.pop()
            && !r.waits
        {
            self.found.extend(r.found);
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        if matches!(e.kind, ExprKind::Await(_)) {
            self.loops.iter_mut().for_each(|r| r.waits = true);
        }
        if let ExprKind::Binary {
            op: BinaryOp::Arith(BinOp::Div | BinOp::Rem),
            rhs,
            ..
        } = &e.kind
            && !self.constant(rhs)
        {
            match self.loops.last_mut() {
                _ if self.every_frame => self.found.push((e, rhs)),
                Some(r) => r.found.push((e, rhs)),
                None => {}
            }
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let every_frame = u
            .handler
            .is_some_and(|h| matches!(h.trigger, Trigger::EveryFrame));
        let mut d = Divisions {
            cx,
            every_frame,
            found: Vec::new(),
            loops: Vec::new(),
        };
        walk::unit(&u, &mut d);
        for (e, rhs) in d.found {
            if !cx.in_program(e.origin) {
                continue;
            }
            let line = cx.line(e.origin).to_string();
            let args = [
                ("expr", cx.text(e.origin).trim()),
                ("line", line.as_str()),
                ("divisor", cx.text(rhs.origin).trim()),
            ];
            let diag = if every_frame {
                cx.diag(Code::DivideInLoop, e.origin, &args)
            } else {
                cx.diag_alternative(Code::DivideInLoop, 0, e.origin, &args)
            };
            out.push(diag.with_item(u.label.clone()));
        }
    }
    out
}
