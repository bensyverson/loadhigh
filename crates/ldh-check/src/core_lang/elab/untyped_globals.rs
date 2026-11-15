//! An untyped top-level `let` that is no constant (03 ▸ Declarations: it
//! takes its value's type), `let HERO_BODY = platformer.Body(…)`: the
//! symbols hold no type for it, so before any body is elaborated each
//! such value is typed once, quietly, in source order, and a read of the
//! name takes that type (names.rs ▸ name_type). One whose value reads a
//! later one stays untyped, a defect where it is read.

use super::super::stmt::{Item, ItemBody, Program};
use super::super::tree::Expr;
use super::{Elab, Lit, Site, Val, Want};
use ldh_ir::ast::{Mutability, Type};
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
            // `rand` is run-time state, D-LET-NOT-CONSTANT's (const_let.rs),
            // the value's one fault: typed for its own faults, never asked
            // for the type no `rand` of literals has (review rv89 F2).
            None if reads_rand(e) => {
                self.judged_alone(e);
                Err(self.elsewhere(e.origin, "a top-level let reading rand"))
            }
            // Anything else is typed by its value, loudly.
            None => self.untyped_value(e, name).map(|t| (t.ty.clone(), Some(t))),
        }
    }

    /// Top-level `let` or `var` `item`, global `id`, valued `e`, whose
    /// written type failed with no report of its own: a type ldh-ir cannot
    /// say (`u8[5000000000]`), one no design settles (`tb.Index`), or a
    /// member of a module ldh-std does not embed, unknown and unreported
    /// (03 Revision 136). The declaration is the gap, read or not (part 12
    /// Revision 71; it took its value's type and ran), its type in the
    /// tree Error. Its value is typed alone for its own faults, as one
    /// meeting an Error place is, and a value that needs the type to type
    /// (`none`, a construction of the type) is no fault of its own.
    pub(super) fn failed_global_decl(
        &mut self,
        item: &Item<'a>,
        id: u32,
        e: &Expr<'a>,
        prog: &mut ldh_ir::ast::Program,
    ) -> super::Reported {
        let written = match &item.body {
            ItemBody::Binding { ty: Some(t), .. } => t.syntax().text(),
            _ => "",
        };
        if !self.constructs_failed_type(e, written) {
            let _ = self.against_error(e);
        }
        let name = item.name.map_or("", |n| n.text);
        let why = self.gap(e.origin, format!("a global of no known type: {name}"));
        let (ty, value) = (self.error_type(why), self.error_expr(e.origin, why));
        if let Some(slot) = prog.globals.get_mut(id as usize) {
            slot.origin = item.origin;
            slot.ty = ty;
            slot.mutability = if item.kind == ItemKind::Var {
                Mutability::Var
            } else {
                Mutability::Let
            };
            slot.value = Some(value);
        }
        why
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
    /// failed, before any body reads it: its declaration reports it
    /// (program.rs ▸ global: a refused type, or the gap, whatever its
    /// value; part 12 Revision 71), so a use is poison, as a parameter's
    /// is (part 12 ▸ Unknown is poison).
    pub(super) fn note_failed_globals(&mut self, core: &Program<'a>) {
        for items in &core.files {
            for item in items {
                let (Some(name), ItemBody::Binding { ty: Some(_), .. }) = (item.name, &item.body)
                else {
                    continue;
                };
                if !matches!(item.kind, ItemKind::Var | ItemKind::Const)
                    || self.decls.globals.id(name.text).is_none()
                    || self.decls.global(name.text).is_some()
                {
                    continue;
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

/// Whether `e` calls `rand`, outside a template's holes (which a stored
/// template reads where it is shown: const_let.rs).
fn reads_rand(e: &Expr<'_>) -> bool {
    use super::super::tree::ExprKind as K;
    match &e.kind {
        K::Call(c) => {
            c.callee.is_rand()
                || c.args
                    .iter()
                    .chain(&c.unbound)
                    .filter_map(super::call_args::written_value)
                    .any(reads_rand)
        }
        K::Unary(_, a) | K::Cast(_, a, _) | K::Field(a, _) | K::OptField(a, _) => reads_rand(a),
        K::Binary(_, a, b) | K::Index(a, b) | K::Coalesce(a, b) => reads_rand(a) || reads_rand(b),
        K::If(c, a, b) => reads_rand(c) || reads_rand(a) || reads_rand(b),
        K::Tuple(xs) | K::List(xs) => xs.iter().any(reads_rand),
        K::Rule { lo, hi, body, .. } => reads_rand(lo) || reads_rand(hi) || reads_rand(body),
        _ => false,
    }
}
