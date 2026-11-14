//! The CST passes' side tables where they keep the flow walk's view (part
//! 12 ▸ The pipeline; 12 Revision 61): the flow walk narrows names itself
//! (optional_flow.rs and its siblings), so a name an `if let` or `guard
//! let` narrowed reads in `expr_types` as its binding's optional, a member
//! through one as Unknown, and an unwrap clause as the value it tests; a
//! protocol loop's name is an array of the protocol, which the effect pass
//! reads as a loop over its conformers. Each entry is written over the
//! elaborator's own type for that node ([`Output::unnarrowed`]).

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Name, Origin, ProtocolId, Type};

use super::super::tree::{Expr, Ident};
use super::{Elab, Val, Work};
use crate::ty::Ty;

impl<'a> Elab<'a, '_> {
    /// Records the binding's own type, `ty` made optional, for the name at
    /// `origin`, which a narrowing reads as `ty`.
    pub fn unnarrowed(&mut self, origin: Origin, ty: &Type) {
        if let (false, Some(key)) = (self.quiet, origin.cst_key()) {
            let old = self.decls.old(&Type::Optional(Box::new(ty.clone())));
            self.out.unnarrowed.insert(key, old);
        }
    }

    /// Whether `e` reads a name an `if let` or `guard let` narrowed.
    pub(super) fn narrowed_read(&self, e: &Typed) -> bool {
        matches!(&e.kind, TKind::Name(Name::Local(slot))
            if self.frame.narrowed.iter().any(|n| n.1 == *slot))
    }

    /// `v`, the value of `value`, where a form asks whether it can be none
    /// (`?.`, `??`, a let clause): a narrowed name is its binding's own
    /// optional there. Whether the narrowing still holds (a wait that can
    /// kill the kind ends it, 03 ▸ Optional references) is the flow walk's,
    /// which judges D-NEVER-NONE where it does (optional_never.rs), so the
    /// elaborator neither refuses the test nor types it as never none.
    pub(super) fn binding_optional(&self, v: Typed, value: &Expr<'a>) -> Typed {
        if !self.narrowed_read(&v) || matches!(v.ty, Type::Optional(_)) {
            return v;
        }
        let super::super::tree::ExprKind::Name(text) = value.kind else {
            return v;
        };
        let Some(&res) = self.names.by_origin.get(&value.origin) else {
            return v;
        };
        match self.name_type(text, res) {
            Ok((name, ty @ Type::Optional(_))) => Typed {
                ty,
                origin: v.origin,
                kind: TKind::Name(name),
            },
            _ => v,
        }
    }

    /// `base.f`, its base's value `b`: a member through a narrowed name,
    /// or through a member of one, is Unknown in the side tables.
    pub(super) fn member_through(
        &mut self,
        origin: Origin,
        b: Val,
        base: &Expr<'a>,
        f: Ident<'a>,
    ) -> Val {
        let read = matches!(&b, Val::Typed(e) if self.narrowed_read(e));
        let through = read
            || base
                .origin
                .cst_key()
                .is_some_and(|k| self.out.narrowed_links.contains(&k));
        let v = self.member_of(origin, b, base, f);
        if let (true, false, Some(key)) = (through, self.quiet, origin.cst_key()) {
            self.out.unnarrowed.insert(key, Ty::Unknown);
            self.out.narrowed_links.insert(key);
        }
        v
    }

    /// Records `e` where `t`, a plain reference, is expected, when it is a
    /// named optional reference: a name an `if let` or `guard let`
    /// narrowed or a member through one (whose binding is the optional),
    /// or an optional named alone (`hurt(c)`, `c: Ball?`). The flow walk
    /// judges each where it knows whether it is unwrapped (optional_judge.rs
    /// ▸ of_passed; rulings ▸ Seventy-eighth round 2), as the walk's typing
    /// recorded them (CheckedProgram::optional_passed).
    #[inline(never)]
    pub(super) fn note_passed(&mut self, e: &Typed, named: bool) {
        if self.quiet {
            return;
        }
        let Some(key) = e.origin.cst_key() else {
            return;
        };
        if named || self.narrowed_read(e) || self.out.narrowed_links.contains(&key) {
            self.out.optional_passed.insert(key);
        }
    }

    /// An unwrap clause at `origin` testing `v`: its entry is the value
    /// tested, a narrowed name's being its binding's optional (the flow
    /// walk's D-NEVER-NONE).
    pub(super) fn record_clause(&mut self, origin: Origin, v: &Typed) {
        self.record(origin, &Work::Known(v.ty.clone()));
        if self.narrowed_read(v) {
            self.unnarrowed(origin, &v.ty);
        }
    }

    /// `for p in P` over protocol `protocol`, its name at `origin`.
    pub(super) fn record_protocol_loop(&mut self, origin: Origin, protocol: ProtocolId) {
        if let (false, Some(key)) = (self.quiet, origin.cst_key()) {
            let one = self.decls.old(&Type::Protocol(protocol));
            self.out
                .expr_types
                .insert(key, Ty::Array(Box::new(one), None));
        }
    }
}
