//! The write statements: `x = e` and a test's `set place = e`, the value of a
//! write whose place failed, and the value judged alone where only its place
//! could type it (called by stmts.rs).

use ldh_ir::ast::{Origin, StmtKind as SK, TestStmt};

use super::super::tree::{Expr, ExprKind, Place};
use super::place::Access;
use super::stmts::{parser, place_kind};
use super::{Elab, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn assign(
        &mut self,
        at: Origin,
        place: &Place<'a>,
        value: &Expr<'a>,
    ) -> Result<SK, Reported> {
        let p = match self.place(place, Access::Write) {
            Ok(p) => p,
            Err(why) => {
                self.refused_write_value(at, place, value);
                return Err(why);
            }
        };
        let site = Site::named(place_kind(&p), self.text(place.origin), at.span);
        // A value written to a literal-only local that its type does not
        // hold names its declaration in the remedy (infer_locals.rs).
        let mark = self.begin_local_write(place, value);
        let value = self.checked(value, Want::Exactly(p.ty.clone(), site));
        self.end_local_write(mark);
        Ok(SK::Assign {
            place: p,
            value: value?,
        })
    }

    /// The value of a write its place refused: where the place still types
    /// as a read (a `let`, a read-only parameter), the value meets that
    /// type, a mistake of its own (`i = 7` past `foes.Index`); else it is
    /// judged alone.
    #[inline(never)]
    fn refused_write_value(&mut self, at: Origin, place: &Place<'a>, value: &Expr<'a>) {
        let quiet = std::mem::replace(&mut self.quiet, true);
        let read = self.place(place, Access::Read);
        self.quiet = quiet;
        match read {
            Ok(p) => {
                let site = Site::named(place_kind(&p), self.text(place.origin), at.span);
                // An unwrapped name's write meant the optional binding, so
                // its value meets that: one report (review rv67a F7).
                let ty = self.unwrapped_binding_type(place).unwrap_or(p.ty);
                let _ = self.checked(value, Want::Exactly(ty, site));
            }
            // `x op= e` is `x = x op e`: the read of `x` is a copy of the
            // place the write just refused, so it is not read again, or the
            // place's error is reported again, worded as the copy's
            // (leaf `ikye36`); `e` meets the operator beside it as beside
            // poison, refused where no partner makes it right (review
            // rv77b F2).
            Err(why) => match &value.kind {
                ExprKind::Binary(op, lhs, rhs)
                    if super::compound_report::is_compound(value.origin) =>
                {
                    let at = self.at(value, *op, lhs, rhs);
                    let r = self.synth(rhs);
                    let _ = self.operands(&at, Val::unknown(lhs.origin, why), r);
                }
                _ => self.judged_alone(value),
            },
        }
    }

    /// A test's `set place = e`: the place typed as a write with no write
    /// rule, the value `Exactly` its type (test_set.rs words it a field).
    #[inline(never)]
    pub(super) fn set_stmt(
        &mut self,
        at: Origin,
        place: &Place<'a>,
        value: Option<&Expr<'a>>,
    ) -> Result<SK, Reported> {
        let value = value.ok_or_else(parser)?;
        let p = match self.place(place, Access::Set) {
            Ok(p) => p,
            Err(why) => {
                self.judged_alone(value);
                return Err(why);
            }
        };
        let site = Site::named("field", self.text(place.origin), at.span);
        let value = self.checked(value, Want::Exactly(p.ty.clone(), site))?;
        Ok(SK::Test(TestStmt::Set { place: p, value }))
    }

    /// A value whose place failed (a write's place, an `emit` of another
    /// count): still judged for its own errors (review rv49 F2, F3), but
    /// where only its place could type it (a tuple, a `.member`, `rand(a,
    /// b)` of literals) without the D-ANNOTATION-NEEDED that would add to
    /// the place's one report (review rv48 F4): a tuple's components are
    /// judged one by one.
    #[inline(never)]
    pub(super) fn judged_alone(&mut self, value: &Expr<'a>) {
        use super::super::tree::{Callee, ExprKind};
        // A variant built with a payload, `.Move(by: w + x)`: only the place
        // types the variant, so its payload is judged alone (review rv50
        // F6).
        if let ExprKind::Call(c) = &value.kind
            && let Callee::Expr(f) = &c.callee
            && matches!(f.kind, ExprKind::Member(_))
        {
            for a in c.args.iter().chain(&c.unbound) {
                if let Some(v) = super::call_args::written_value(a) {
                    self.judged_alone(v);
                }
            }
            return;
        }
        if !super::operands::needs_context(value) {
            let _ = self.synth(value);
            return;
        }
        match &value.kind {
            ExprKind::Tuple(items) => {
                for i in items {
                    self.judged_alone(i);
                }
            }
            ExprKind::Call(c) => self.rand_alone(c),
            _ => {}
        }
    }
}
