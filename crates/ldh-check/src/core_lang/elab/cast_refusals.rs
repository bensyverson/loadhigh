//! An `as` 04 §6 gives no conversion for (part 12 Revision 46): D-TYPE-
//! MISMATCH at the operand, naming what the target converts from, with a
//! remedy that writes a conversion that exists where one does. 03 ▸
//! Numbers lists them: among numbers, a `bool` to an integer or to `fx` or
//! `px` (0 or 1; Ben's ruling of 2026-11-13), an
//! enum, a `Dir`, a typed index or a row to an integer, an integer, a
//! typed index or a row to a typed index or a row (question 332's remedy),
//! an integer to an enum or a `Dir`, and a row to its record; no `as`
//! converts to or from a vector (04 §6, the `v2` with `vel2` row).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Link, Origin, Type};
use ldh_tables::Scalar;

use super::{Elab, Reported};

impl Elab<'_, '_> {
    /// D-TYPE-MISMATCH at `e`, the operand of the cast at `origin`, which
    /// no conversion takes to `target`.
    #[inline(never)]
    pub(super) fn no_conversion(&mut self, origin: Origin, e: &Typed, target: &Type) -> Reported {
        let operand = self.text(e.origin);
        // What a remedy pastes, parenthesized where the operand is compound,
        // so the remedy followed types (review rv68a F4).
        let pasted = pasted(e, operand);
        let got = self.decls.name(&e.ty);
        let to = self.decls.name(target);
        let vector = |t: &Type| matches!(t, Type::V2 | Type::Vel2);
        let (want, remedy) = match target {
            Type::Scalar(s) if *s != Scalar::Bool && vector(&e.ty) => (
                "a number".to_owned(),
                format!("no as converts a vector: convert a component, {pasted}.x as {to}"),
            ),
            Type::Scalar(s) if s.fixed() => (
                "a number".to_owned(),
                format!("as gives {to} only from a number or a bool"),
            ),
            Type::Scalar(s) if s.integer() => (
                "a number".to_owned(),
                format!(
                    "as gives {to} only from a number, a bool, an enum, a Dir, an index or a row"
                ),
            ),
            Type::Index(..) | Type::Row(..) => (
                "an integer".to_owned(),
                format!("as gives {to} only from an integer, an index or a row"),
            ),
            // `k as Dir` converts an integer as `k as E` does (03 ▸ Numbers;
            // review rv68a F5).
            Type::Enum(_) | Type::Dir | Type::Frame(_) => (
                "an integer".to_owned(),
                format!("as gives {to} only from an integer"),
            ),
            t if vector(t) => (
                to.clone(),
                format!("no as converts to {to}: build it from its components, (x, y)"),
            ),
            Type::Scalar(Scalar::Bool) => (to.clone(), to_bool_remedy(&e.ty, &pasted)),
            _ => (to.clone(), format!("no as converts to {to}")),
        };
        let place = self.text(origin);
        let d = self
            .catalog(
                Code::TypeMismatch,
                e.origin,
                &[
                    ("want", &want),
                    ("place", place),
                    ("got", &got),
                    ("expr", operand),
                ],
            )
            .with_remedy(remedy);
        self.report(d)
    }
}

/// Operand `e`, written `text`, as a remedy pastes it before `as`, `.x` or
/// `!=`: in parentheses where it is compound, since the tree drops the
/// parentheses written around it (`(a == b) as fx`). Decided by the
/// syntax it was written as where it has any, since the elaborator folds
/// `1 + 2` to a constant (review rv69 F2); by its typed node otherwise.
fn pasted(e: &Typed, text: &str) -> String {
    use ldh_ir::ast::ExprKind as K;
    use ldh_syntax::NodeKind as N;
    if let Link::Cst(k) = e.origin.link {
        let compound = [
            N::BinExpr,
            N::UnaryExpr,
            N::CastExpr,
            N::IsExpr,
            N::CoalesceExpr,
            N::IfExpr,
            N::SpawnExpr,
            N::AwaitExpr,
        ];
        return if compound.iter().any(|n| *n as u16 == k.0) {
            format!("({text})")
        } else {
            text.to_owned()
        };
    }
    match e.kind {
        K::Unary { .. }
        | K::Binary { .. }
        | K::Convert { .. }
        | K::If { .. }
        | K::Coalesce { .. }
        | K::Is { .. }
        | K::Spawn(_)
        | K::Await(_) => format!("({text})"),
        _ => text.to_owned(),
    }
}

/// The remedy of a cast to `bool` from `got`, the operand pasted as
/// `pasted`: `!= 0` compares only a number, so a tag, an index or a row is
/// converted to an integer first (review rv68a F4).
fn to_bool_remedy(got: &Type, pasted: &str) -> String {
    match got {
        Type::Scalar(s) if *s != Scalar::Bool => {
            format!("no as converts to bool: compare it, {pasted} != 0")
        }
        Type::Enum(_) | Type::Dir => {
            format!("no as converts to bool: compare it as an integer, ({pasted} as u8) != 0")
        }
        Type::Index(..) | Type::Row(..) => {
            format!("no as converts to bool: compare it as an integer, ({pasted} as u16) != 0")
        }
        _ => "no as converts to bool".to_owned(),
    }
}
