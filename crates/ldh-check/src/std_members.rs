//! Members of an embedded std module, `m.item` (std_modules.rs): a value,
//! a callee, or a name the module lacks (D-UNKNOWN-NAME). A module ldh-std
//! does not embed is opaque here, its members Unknown; a `use` of a path
//! that is neither is D-UNKNOWN-NAME at the path.

use ldh_syntax::ast::{Expr, Name, Node, Place, PlaceSeg};

use crate::check::Checker;
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// `m.member` as a value, `m` the module reached by `base` (at `at`): a
    /// write-only register's read is D-REGISTER-WRITE-ONLY.
    pub fn std_value(&mut self, module: &str, member: Name<'a>) -> Ty {
        self.std_member_ty(module, member)
    }

    /// `m.member`'s type, `m` the module reached by `base` (at `at`), read
    /// or written.
    fn std_member_ty(&mut self, module: &str, member: Name<'a>) -> Ty {
        if self.syms.std_module(module).is_none() {
            return Ty::Unknown;
        }
        match self.syms.std_member(module, member.text) {
            Some((q, Def::Var | Def::Const)) => self.syms.global(q).cloned().unwrap_or(Ty::Unknown),
            // A protocol's live conformers, as a program's protocol is
            // (expr.rs ▸ def_value; review rv52 F4).
            Some((q, Def::Protocol)) => Ty::Array(Box::new(Ty::Protocol(q.to_owned())), None),
            // A member the module lacks is the elaborator's D-UNKNOWN-NAME
            // (std_names.rs ▸ unknown_std_member).
            Some(_) | None => Ty::Unknown,
        }
    }

    /// The type of place `m.v…` (`reg.scx = 4`), `m` the module reached by
    /// `module`, at `at`: the global as `m.v` read is; a module's `let` is
    /// no place (D-LET-REASSIGNED), nor is a read-only register
    /// (D-BUILTIN-READONLY; rulings ▸ Sixty-ninth round 1), whose type
    /// stands.
    pub fn std_place(
        &mut self,
        module: &str,
        segs: &[PlaceSeg<'a>],
        text: &str,
        at: Node<'a>,
        write: bool,
    ) -> Ty {
        let Some(PlaceSeg::Field(f)) = segs.first() else {
            return Ty::Unknown;
        };
        // A std constant written: the elaborator's D-LET-REASSIGNED.
        if write && let Some((_, Def::Const)) = self.syms.std_member(module, f.text) {
            return Ty::Unknown;
        }
        // A write-only register read is the elaborator's
        // D-REGISTER-WRITE-ONLY (owners.rs ▸ elaborator_only).
        let t = if write {
            self.std_member_ty(module, *f)
        } else {
            self.std_value(module, *f)
        };
        self.walk_segments(t, &segs[1..], text, at.range().0, write)
    }

    /// D-TYPE-AS-VALUE at `name`, a module a `use` reaches, named alone
    /// where a value or a place stands (`k = reg`; review rv60 F4), worded
    /// by std_modules.rs ▸ module_as_value as the elaborator words it.
    #[inline(never)]
    pub(crate) fn module_as_value(&mut self, name: Name<'a>) -> Ty {
        let (message, remedy) = self.syms.module_as_value(name.text);
        let span = self.parse.span(name.token.start, name.token.end());
        let d = ldh_diag::Diagnostic::new(ldh_diag::Code::TypeAsValue, span, message)
            .with_remedy(remedy);
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
        Ty::Unknown
    }

    /// A name `use std.m { name }` brought, written as a place: its type
    /// as the name read is (a read-only register written is the
    /// elaborator's D-BUILTIN-READONLY).
    pub fn imported_place(&mut self, name: Name<'a>) -> Ty {
        self.imported_typed(name)
    }

    /// When a call's callee is `m.f` for an embedded std module `m`:
    /// `Some(Some(m.f))`, its qualified name, or `Some(None)` when the
    /// module has no `f` (the elaborator's D-UNKNOWN-NAME). None for any other callee.
    #[inline(never)]
    pub fn std_callee(
        &mut self,
        place: Option<Place<'a>>,
        callee: Option<Expr<'a>>,
    ) -> Option<Option<&'a str>> {
        let (base, member, base_node) = match (place, callee) {
            (Some(p), _) => match (p.base(), p.segments().as_slice()) {
                (Some(b), [PlaceSeg::Field(m)]) => (b, *m, None),
                (Some(b), []) => return self.imported_callee(b),
                _ => return None,
            },
            (None, Some(Expr::Name(n))) => return self.imported_callee(n.name()?),
            (None, Some(Expr::Field(f))) => match (f.base(), f.name()) {
                (Some(Expr::Name(n)), Some(m)) => (n.name()?, m, Some(n.0)),
                _ => return None,
            },
            _ => return None,
        };
        if self.local(base.text).is_some()
            || self.owner_field(base.text).is_some()
            || self.syms.def(base.text) != Some(Def::Module)
        {
            return None;
        }
        self.syms.std_module(base.text)?;
        if let Some(n) = base_node {
            let key = self.key(n);
            self.out
                .resolutions
                .insert(key, Resolution::Item(Def::Module));
        }
        match self.syms.std_member(base.text, member.text) {
            Some((q, _)) => Some(Some(q)),
            None => Some(None),
        }
    }

    /// A callee `f` that `use std.m { f }` brought (imports.rs): typed as
    /// `m.f` when its module is embedded and has it; `Some(None)` after
    /// D-AMBIGUOUS-NAME; None, an untyped call, otherwise.
    fn imported_callee(&mut self, name: Name<'a>) -> Option<Option<&'a str>> {
        if self.local(name.text).is_some()
            || self.owner_field(name.text).is_some()
            || self.syms.def(name.text) != Some(Def::Imported)
        {
            return None;
        }
        if self
            .syms
            .imports
            .get(name.text)
            .is_some_and(|m| m.len() > 1)
        {
            self.imported(name);
            return Some(None);
        }
        let (q, _) = self.imported(name)?;
        Some(Some(q))
    }
}
