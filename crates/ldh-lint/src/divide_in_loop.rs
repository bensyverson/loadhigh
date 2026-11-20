//! L-DIVIDE-IN-LOOP (08 ▸ Lint catalog; cost, 06): `/` or `%` by a value
//! that is not a constant, in an `every frame` handler, is a software loop
//! on the SM83 in every tick.
//!
//! Reach: each division or remainder in the body or guard of an actor's
//! or a scene's `every frame` handler, at the operation (a compound `/=`
//! or `%=` included). The divisor is constant when it is a literal, a
//! top-level `let`, or a conversion of one. Not followed: a callable the
//! handler calls, which may be called from elsewhere too; a script's
//! `loop` with a `wait`, which 08's row does not name.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{BinaryOp, Expr, ExprKind, Mutability, Name, Trigger};
use ldh_tables::BinOp;

use crate::Ctx;
use crate::walk::{self, Visit};

struct Divisions<'a, 'c> {
    cx: &'c Ctx<'a>,
    found: Vec<(&'a Expr, &'a Expr)>,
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
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Binary {
            op: BinaryOp::Arith(BinOp::Div | BinOp::Rem),
            rhs,
            ..
        } = &e.kind
            && !self.constant(rhs)
        {
            self.found.push((e, rhs));
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        if !u
            .handler
            .is_some_and(|h| matches!(h.trigger, Trigger::EveryFrame))
        {
            continue;
        }
        let mut d = Divisions {
            cx,
            found: Vec::new(),
        };
        walk::unit(&u, &mut d);
        for (e, rhs) in d.found {
            if !cx.in_program(e.origin) {
                continue;
            }
            let line = cx.line(e.origin).to_string();
            out.push(
                cx.diag(
                    Code::DivideInLoop,
                    e.origin,
                    &[
                        ("expr", cx.text(e.origin).trim()),
                        ("line", &line),
                        ("divisor", cx.text(rhs.origin).trim()),
                    ],
                )
                .with_item(u.label.clone()),
            );
        }
    }
    out
}
