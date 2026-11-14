//! An `emit`'s values (rulings ▸ Eighty-first round 4; design part 12 ▸
//! Positions): each where its declared type is expected, as a call's
//! argument is, so a value of a type the place does not take is
//! D-EMIT-MISMATCH (the call's D-TYPE-MISMATCH, worded for the `emit`),
//! one that would narrow D-NARROWING and a literal the type does not hold
//! D-LITERAL-RANGE, as at a call.

use ldh_ir::ast::{Expr as Typed, Origin};

use super::super::tree::{Arg, Callee, ExprKind};
use super::stmts::parser;
use super::{Elab, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    /// The values of `emit event(args)` at `at`, an event declared with as
    /// many values.
    #[inline(never)]
    pub(super) fn emit_values(
        &mut self,
        at: Origin,
        event: &str,
        args: &[Arg<'a>],
    ) -> Result<Vec<Typed>, Reported> {
        let payload = self
            .event_payload(event)
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let decl = self.declared_at(event, at);
        let mut values = Vec::new();
        let mut failed = None;
        for (i, a) in args.iter().enumerate() {
            let Some(e) = super::call_args::written_value(a) else {
                failed = Some(parser());
                continue;
            };
            let r = match payload.get(i).cloned().flatten() {
                Some(t) => {
                    let site = Site::emit(event, i + 1, decl.clone());
                    self.checked(e, Want::Exactly(t, site))
                }
                // The declaration reports its type: the value is poison.
                None => {
                    self.judged_alone(e);
                    Err(Reported::issued())
                }
            };
            match r {
                Ok(v) => values.push(v),
                Err(why) => failed = Some(why),
            }
        }
        match failed {
            Some(why) => Err(why),
            None => Ok(values),
        }
    }

    /// The values of an `emit` refused whole (its count disagrees with the
    /// declaration's, or its event is not declared), judged for their own
    /// errors, as a call's arguments are where its callee is refused.
    pub(super) fn emit_values_alone(&mut self, args: &[Arg<'a>]) {
        for a in args {
            let Some(e) = super::call_args::written_value(a) else {
                continue;
            };
            // A variant built with a payload is judged by its parts
            // (stmts.rs ▸ judged_alone), as is what needs a context.
            let built = matches!(&e.kind, ExprKind::Call(c)
                if matches!(&c.callee, Callee::Expr(f) if matches!(f.kind, ExprKind::Member(_))));
            if built || super::operands::needs_context(e) {
                self.judged_alone(e);
            } else {
                let _ = self.synth(e);
            }
        }
    }
}
