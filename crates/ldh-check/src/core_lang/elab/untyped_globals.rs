//! An untyped top-level `let` that is no constant (03 ▸ Declarations: it
//! takes its value's type), `let HERO_BODY = platformer.Body(…)`: the
//! symbols hold no type for it, so before any body is elaborated each
//! such value is typed once, quietly, in source order, and a read of the
//! name takes that type (names.rs ▸ name_type). One whose value reads a
//! later one stays untyped, a defect where it is read.

use super::super::stmt::{ItemBody, Program};
use super::Elab;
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
}
