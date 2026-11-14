//! A program's names for an embedded std module's members (03 ▸ How
//! `use std.m` resolves): `m.f(…)`, `m.R(…)`, `m.CONST`, `m.E.member`, and
//! a name `use std.m { f }` brought, each the member's qualified
//! declaration (`sound.stop`), which std_merge.rs puts in the typed AST. A
//! module ldh-std does not embed has no declarations to name, so its
//! members stay the defects they were.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Name, Origin};

use super::super::resolve::Res;
use super::super::tree::{Call, Expr, ExprKind, Ident};
use super::{Elab, Val};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// Member `member` of `base` when `base` names an embedded std module
    /// no local or field hides: its qualified name and what it declares.
    pub(super) fn std_member_of(&self, base: &Expr<'a>, member: &str) -> Option<(&'a str, Def)> {
        let ExprKind::Name(n) = &base.kind else {
            return None;
        };
        if self.names.by_origin.get(&base.origin) != Some(&Res::Item(Def::Module)) {
            return None;
        }
        self.decls.syms.std_member(n, member)
    }

    /// `m.member` read as a value, `base` naming module `m`: a `let` or
    /// `var` is its global; a declaration alone is what the same name
    /// written bare would be; one the module lacks was today's checker's
    /// D-UNKNOWN-NAME, so it is a defect here only with no error before.
    pub(super) fn std_value(&mut self, origin: Origin, base: &Expr<'a>, f: Ident<'a>) -> Val {
        match self.std_member_of(base, f.text) {
            // `reg.ly`: the register at its address (ldh_std::reg); a
            // write-only one reads back $FF, reported at the module's name
            // as today's checker reported it.
            Some((q, Def::Var)) if let Some((r, access, ty)) = self.decls.register(q) => {
                if let Some(why) = self.write_only_read(q, access, base.origin) {
                    return Val::unknown(origin, why);
                }
                Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::Name(Name::Register(r)),
                })
            }
            Some((q, Def::Var | Def::Const)) => match self.decls.global(q) {
                Some((g, ty)) => Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::Name(Name::Global(g)),
                }),
                None => {
                    let why = self.defect(origin, format!("no type for {q}"));
                    Val::unknown(origin, why)
                }
            },
            // `sequencer.keys`, a module's table, as the same table written
            // bare is (names.rs ▸ table_value).
            Some((q, Def::Table)) => match self.table_value(q) {
                Some((name, ty)) => Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::Name(name),
                }),
                None => {
                    let why = self.defect(origin, format!("no type for the table {q}"));
                    Val::unknown(origin, why)
                }
            },
            Some((q, def)) => {
                let why = self.defect(
                    origin,
                    format!("not yet elaborated: {q}, a {def:?}, as a value"),
                );
                Val::unknown(origin, why)
            }
            None if let ExprKind::Name(m) = base.kind
                && let Some(why) = self.unknown_std_member(m, base.origin, f) =>
            {
                Val::unknown(origin, why)
            }
            None => {
                let why = self.defect(
                    origin,
                    format!(
                        "not yet elaborated: a member of an unembedded std module, {}",
                        f.text
                    ),
                );
                Val::unknown(origin, why)
            }
        }
    }

    /// D-UNKNOWN-NAME for `module.member`, from the module's name at `at`
    /// to the member's end, with the nearest declared names, where
    /// `module` is an embedded std module that lacks the member: moved
    /// from the walk (std_members.rs ▸ unknown_std_member; question 428
    /// (c)), kept whatever else is reported. None anywhere else.
    pub(super) fn unknown_std_member(
        &mut self,
        module: &str,
        at: Origin,
        member: Ident<'a>,
    ) -> Option<super::Reported> {
        let syms = self.decls.syms;
        if syms.std_module(module).is_none() || syms.std_member(module, member.text).is_some() {
            return None;
        }
        let qualified = format!("{module}.{}", member.text);
        let nearest = crate::nearest::closest(&qualified, syms.defs.keys().copied()).join(", ");
        let file = self.files.get(at.file.0 as usize)?;
        let range = (at.span.start as usize, member.span.end as usize);
        let d = crate::nearest::unknown_name(syms, file, &qualified, &nearest, range);
        self.report_moved(vec![d]);
        Some(super::Reported::issued())
    }

    /// A call of `n`, which has no signature of its own: the std member
    /// `use std.m { n }` brought (`stop(.wave)` is `sound.stop`), else a
    /// defect. Out of line: the call path is on the nested-expression
    /// recursion (project/gotchas.md).
    #[inline(never)]
    pub(super) fn imported_call(&mut self, c: &Call<'a>, n: &str) -> Val {
        match self.imported_member(n) {
            Some((q, def @ (Def::Fn | Def::Proc))) => self.declared_call(c, q, def),
            _ => self.not_callable(c, "a callable with no signature"),
        }
    }

    /// The qualified member `name` stands for when `use std.m { name }`
    /// brought it from an embedded module, and only one module did (two
    /// are D-AMBIGUOUS-NAME, today's checker's).
    /// D-REGISTER-WRITE-ONLY at `origin`, a read of register `q` (`reg.nr13`)
    /// whose access is `access`, when it is write-only (rulings ▸
    /// Seventieth round 3), the walk's report no longer (owners.rs ▸
    /// elaborator_only).
    #[inline(never)]
    pub(super) fn write_only_read(
        &mut self,
        q: &str,
        access: ldh_std::reg::Access,
        origin: Origin,
    ) -> Option<super::Reported> {
        if access.readable() {
            return None;
        }
        let d = self.catalog(ldh_diag::Code::RegisterWriteOnly, origin, &[("place", q)]);
        Some(self.report(d))
    }

    /// `name`, which `use std.hw.gb.reg { name }` brought, read: the
    /// refusal of a write-only register's read, else None.
    #[inline(never)]
    pub(super) fn imported_register_read(&mut self, name: &str, origin: Origin) -> Option<Val> {
        let (q, Def::Var) = self.imported_member(name)? else {
            return None;
        };
        let (_, access, _) = self.decls.register(q)?;
        let why = self.write_only_read(q, access, origin)?;
        Some(Val::unknown(origin, why))
    }

    pub(super) fn imported_member(&self, name: &str) -> Option<(&'a str, Def)> {
        let syms = self.decls.syms;
        if syms.def(name) != Some(Def::Imported) {
            return None;
        }
        let [(_, module)] = syms.imports.get(name)?.as_slice() else {
            return None;
        };
        syms.std_member(module, name)
    }
}
