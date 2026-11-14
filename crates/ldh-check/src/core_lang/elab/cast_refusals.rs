//! An `as` 04 §6 gives no conversion for (part 12 Revision 46): D-TYPE-
//! MISMATCH at the operand, naming what the target converts from, with a
//! remedy that writes a conversion that exists where one does. 03 ▸
//! Numbers lists them: among numbers, a `bool` to an integer (0 or 1), an
//! enum, a `Dir`, a typed index or a row to an integer, an integer, a
//! typed index or a row to a typed index or a row (question 332's remedy),
//! an integer to an enum or a `Dir`, and a row to its record; no `as`
//! converts to or from a vector (04 §6, the `v2` with `vel2` row).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, Origin, Type};
use ldh_tables::Scalar;

use super::{Elab, Reported};

impl Elab<'_, '_> {
    /// D-TYPE-MISMATCH at `e`, the operand of the cast at `origin`, which
    /// no conversion takes to `target`.
    #[inline(never)]
    pub(super) fn no_conversion(&mut self, origin: Origin, e: &Typed, target: &Type) -> Reported {
        let operand = self.text(e.origin);
        let got = self.decls.name(&e.ty);
        let to = self.decls.name(target);
        let vector = |t: &Type| matches!(t, Type::V2 | Type::Vel2);
        let (want, remedy) = match target {
            Type::Scalar(s) if s.fixed() && e.ty == Type::BOOL => (
                "a number".to_owned(),
                format!("as converts a bool to an integer only: write ({operand} as u8) as {to}"),
            ),
            Type::Scalar(s) if *s != Scalar::Bool && vector(&e.ty) => (
                "a number".to_owned(),
                format!("no as converts a vector: convert a component, {operand}.x as {to}"),
            ),
            Type::Scalar(s) if s.fixed() => (
                "a number".to_owned(),
                format!("as gives {to} only from a number"),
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
            Type::Enum(_) => (
                "an integer".to_owned(),
                format!("as gives {to} only from an integer"),
            ),
            t if vector(t) => (
                to.clone(),
                format!("no as converts to {to}: build it from its components, (x, y)"),
            ),
            Type::Scalar(Scalar::Bool) => (
                to.clone(),
                format!("no as converts to bool: compare it, {operand} != 0"),
            ),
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
