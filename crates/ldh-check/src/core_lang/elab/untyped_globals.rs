//! An untyped top-level `let` that is no constant (03 ▸ Declarations: it
//! takes its value's type), `let HERO_BODY = platformer.Body(…)`: the
//! symbols hold no type for it, so before any body is elaborated each
//! such value is typed once, quietly, in source order, and a read of the
//! name takes that type (names.rs ▸ name_type). One whose value reads a
//! later one stays untyped, a defect where it is read.

use super::super::stmt::{ItemBody, Program};
use super::super::tree::Expr;
use super::{Elab, Lit, Site, Val, Want};
use ldh_ir::ast::Type;
use ldh_syntax::ast::ItemKind;

impl<'a> Elab<'a, '_> {
    /// Top-level `let` or `var` `name`: its id and type, the symbols' or
    /// the one its value gave an untyped `let`. Out of line: a name is
    /// read at the deepest point of every nested expression
    /// (project/gotchas.md).
    #[inline(never)]
    pub(super) fn global_named(&self, name: &str) -> Option<(ldh_ir::ast::GlobalId, Type)> {
        self.decls.global(name).or_else(|| {
            let g = self.decls.globals.id(name)?;
            let ty = self.untyped_globals.get(name)?;
            Some((ldh_ir::ast::GlobalId(g), ty.clone()))
        })
    }

    /// The value of untyped top-level `let` `name`, `e`. One of fixed-point
    /// literals alone is a constant, its literal at each use (04:82; rulings ▸
    /// Fifty-sixth round 2), which every use judges where a type meets it:
    /// its declaration gives it its default, or `px` past `fx`, only
    /// quietly, so `let H = 128.0` is no error until a place that cannot
    /// hold it reads `H`. Past `px` too (`let H = 40000.0`) it is no error
    /// (review rv53 F5): no type holds its value, so the declaration is a
    /// `px` with no stored value, and only its uses, each its literal, are
    /// judged. The declaration's type and value.
    pub(super) fn untyped_global_value(
        &mut self,
        e: &Expr<'a>,
        name: &str,
    ) -> Result<(Type, Option<ldh_ir::ast::Expr>), super::Reported> {
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(e);
        let typed = match v {
            // An integer literal's default holds it, or no type does.
            Val::Lit {
                lit: Lit::Fixed(_) | Lit::Exact(_),
                origin,
            } => Some(self.typed(v.clone()).or_else(|_| {
                let px = Want::Exactly(Type::PX, Site::named("let", name, origin.span));
                let v = self.fit(v, &px);
                self.typed(v)
            })),
            _ => None,
        };
        self.quiet = quiet;
        match typed {
            Some(Ok(t)) => Ok((t.ty.clone(), Some(t))),
            // Past px: the quiet pass reported nothing, and none is due.
            Some(Err(_)) => Ok((Type::PX, None)),
            // Anything else is typed by its value, loudly.
            None => self.untyped_value(e, name).map(|t| (t.ty.clone(), Some(t))),
        }
    }

    /// Whether global `name`'s value `e` types alone, quietly: what
    /// [`Self::untyped_global_value`] would then type it by.
    pub(super) fn types_alone(&mut self, e: &Expr<'a>, name: &str) -> bool {
        let quiet = std::mem::replace(&mut self.quiet, true);
        let ok = self.untyped_global_value(e, name).is_ok();
        self.quiet = quiet;
        ok
    }

    /// Types the untyped `let`s of `core` the symbols leave untyped.
    pub(super) fn type_untyped_globals(&mut self, core: &Program<'a>) {
        for items in &core.files {
            for item in items {
                let (
                    ItemKind::Const,
                    Some(name),
                    ItemBody::Binding {
                        init: Some(e),
                        ty: None,
                    },
                ) = (item.kind, item.name, &item.body)
                else {
                    continue;
                };
                if self.decls.global(name.text).is_some() {
                    continue;
                }
                let file = item.origin.file.0;
                self.enter_item(file, item);
                let quiet = std::mem::replace(&mut self.quiet, true);
                let v = self.untyped_value(e, name.text);
                self.quiet = quiet;
                if let Ok(v) = v {
                    self.untyped_globals.insert(name.text.to_owned(), v.ty);
                }
            }
        }
    }

    /// Notes each top-level `let` or `var` of `core` whose written type
    /// failed and whose declaration reports it (program.rs ▸ global: a
    /// refused type, or no value that types alone), before any body reads
    /// it: a use is poison, as a parameter's is (part 12 ▸ Unknown is
    /// poison). One whose value types alone takes that type at its
    /// declaration, which reports nothing (03 Revision 136), so its uses
    /// stay the checker's gap.
    pub(super) fn note_failed_globals(&mut self, core: &Program<'a>) {
        for items in &core.files {
            for item in items {
                let (Some(name), ItemBody::Binding { init, ty: Some(_) }) = (item.name, &item.body)
                else {
                    continue;
                };
                if !matches!(item.kind, ItemKind::Var | ItemKind::Const)
                    || self.decls.globals.id(name.text).is_none()
                    || self.decls.global(name.text).is_some()
                {
                    continue;
                }
                if let Some(e) = init {
                    self.enter_item(item.origin.file.0, item);
                    if self.types_alone(e, name.text) {
                        continue;
                    }
                }
                self.failed_globals.insert(name.text.to_owned());
            }
        }
    }

    /// The id of top-level `let` or `var` `name` when its written type
    /// failed and its declaration reports it ([`Self::note_failed_globals`]).
    pub(super) fn failed_global(&self, name: &str) -> Option<ldh_ir::ast::GlobalId> {
        if !self.failed_globals.contains(name) {
            return None;
        }
        self.decls.globals.id(name).map(ldh_ir::ast::GlobalId)
    }
}
