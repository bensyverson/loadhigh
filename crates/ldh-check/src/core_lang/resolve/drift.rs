//! The desugarer's scope decisions, checked against the resolver's: it
//! inlines an untyped top-level `let` only where nothing nearer hides the
//! name (a local, an owner's field, and, read bare as a value in an actor,
//! a root `Actor` field), and puts a call's arguments in parameter order
//! only where no local or owner's field hides the callee, asked of its own
//! scope stack (scope.rs). Each disagreement is drift, a desugarer bug the
//! corpus test fails on. The effectful-right-side decisions (assign.rs ▸
//! effectful) are not checked here.

use ldh_ir::ast::Origin;

use crate::builtins;
use crate::symbols::Def;

use super::super::tree::{Call, Callee, ExprKind, PlaceBase};
use super::{Res, Resolver};

impl<'a> Resolver<'a, '_> {
    fn drift(&mut self, origin: Origin, why: &str) {
        let at = self
            .parse
            .span(origin.span.start as usize, origin.span.end as usize);
        self.out
            .drift
            .push(format!("{}:{}: {why}", at.file, at.start));
    }

    /// A constant's use the desugarer inlined, read as a value or as a
    /// field read's base: the name must mean the constant there (an actor's
    /// root field hides it as a value only). Recorded as today's checker
    /// records the name.
    pub fn constant(&mut self, origin: Origin, field_base: bool) {
        let source = self.parse.source();
        let name = &source[origin.span.start as usize..origin.span.end as usize];
        let res = if field_base {
            self.field_base_res(name)
        } else {
            let res = self.value_res(name);
            self.shadows_frame(name, origin.span, res);
            res
        };
        if res != Res::Item(Def::Const) {
            self.drift(origin, "inlined a constant its name does not mean here");
        }
        self.record(name, origin, Res::Item(Def::Const));
    }

    /// A name left as written: if it means an inlined constant here, the
    /// desugarer should have inlined it.
    pub fn drift_name(&mut self, name: &str, origin: Origin, res: Res) {
        if res == Res::Item(Def::Const) && self.constants.contains(name) {
            self.drift(origin, "left a constant's use as a name");
        }
    }

    /// A call: with its parameters known, its callee's name must not be
    /// hidden; with them not known, a callee meaning a declared callable,
    /// record or fixed-signature built-in must have been hidden.
    pub fn drift_call(&mut self, c: &Call<'a>, res: Option<Res>) {
        if c.origin.sugar == Some(ldh_ir::ast::Sugar::Clamp) {
            if self.callee_res("clamp") != Res::Builtin {
                self.drift(c.origin, "rewrote a clamp that is not the built-in");
            }
            return;
        }
        let base = match &c.callee {
            Callee::Expr(e) => match &e.kind {
                ExprKind::Name(n) => Some(*n),
                _ => None,
            },
            Callee::Place(p) => match p.base {
                PlaceBase::Name(id) if p.segs.is_empty() => Some(id.text),
                _ => None,
            },
        };
        let (Some(name), Some(res)) = (base, res) else {
            return;
        };
        let known = match res {
            // An imported name's parameters depend on its module being
            // embedded, which the desugarer asks itself.
            Res::Item(d) if d.is_callable() => {
                self.syms.def(name) != Some(Def::Imported) && self.syms.callable(name).is_some()
            }
            Res::Item(Def::Record) => self.syms.records.contains_key(name),
            Res::Builtin => builtins::signature(name).is_some(),
            _ => false,
        };
        if c.name.is_some() && res.hides() {
            self.drift(c.origin, "ordered the arguments of a callee a local hides");
        } else if c.name.is_none() && known {
            self.drift(c.origin, "left the arguments of a known callee as written");
        }
    }
}
