//! Written types against the file's own `use` lines (rulings ▸ Seventieth
//! round 1: `use` is per file). The declarations' facts come from the
//! program's symbols, where every file's `use` reaches; a written type is
//! resolved again against the view of the symbols its own file has
//! (use_scope.rs), as today's checker resolves it in that file's walk, so
//! `sound.Env` in a file without `use std.sound` is D-UNKNOWN-NAME here too
//! (review rv62 F1), with the missing `use` as its remedy and fix.

use ldh_diag::Code;
use ldh_ir::ast::Origin;
use ldh_syntax::ast::{ItemKind, TypeRef};

use super::super::stmt::{Item, ItemBody};
use super::{Elab, Reported};
use crate::symbols::{Symbols, TypeError};

impl<'a> Elab<'a, '_> {
    /// Fills [`Elab::file_syms`]: each file's own view of the symbols.
    pub(super) fn per_file_symbols(&mut self) {
        let syms = self.decls.syms;
        self.file_syms = (0..self.files.len())
            .map(|i| crate::use_scope::file_symbols(syms, self.files, i))
            .collect();
    }

    /// The symbols the file being elaborated sees.
    pub(super) fn syms_here(&self) -> &Symbols<'a> {
        self.file_syms
            .get(self.frame.file as usize)
            .and_then(|s| s.as_deref())
            .unwrap_or(self.decls.syms)
    }

    /// D-UNKNOWN-NAME for `name`, the head of a written type at `at`, with
    /// the `use` that would declare it as remedy and fix where one would
    /// (nearest.rs ▸ missing_use_fix, as today's checker gives it).
    pub(super) fn unknown_type(&mut self, name: &str, at: Origin) -> Reported {
        let d = self.catalog_also(Code::UnknownName, at, &[("name", name)]);
        let d = match self.syms_here().missing_use(name) {
            Some(line) => {
                let parse = &self.files[at.file.0 as usize];
                crate::nearest::missing_use_fix(d, parse, &line)
            }
            None => d,
        };
        self.report(d)
    }

    /// D-UNKNOWN-NAME for each type `item`'s declaration writes (a
    /// parameter's, a result's, a top-level binding's, a field's) that
    /// names nothing in its file, before the item is elaborated against
    /// the program's facts. A union's payloads are not judged, as today's
    /// checker judges none (it resolves no payload type in its walk).
    pub(super) fn declared_types(&mut self, item: &Item<'a>) -> Result<(), Reported> {
        let word = match item.kind {
            ItemKind::Fn => "fn",
            ItemKind::Task => "task",
            ItemKind::Proc => "proc",
            ItemKind::Var => "var",
            ItemKind::Const => "let",
            ItemKind::Record => "record",
            ItemKind::Actor => "actor",
            ItemKind::Scene => "scene",
            _ => return Ok(()),
        };
        let mut written: Vec<(TypeRef<'a>, Origin)> = Vec::new();
        match &item.body {
            ItemBody::Callable { params, ret, .. } => {
                written.extend(params.iter().filter_map(|p| Some((p.ty?, p.origin))));
                written.extend(ret.map(|t| (t, item.origin)));
            }
            ItemBody::Binding { ty, .. } => written.extend(ty.map(|t| (t, item.origin))),
            ItemBody::Owner { fields, .. } | ItemBody::Record { fields } => {
                written.extend(fields.iter().filter_map(|p| Some((p.ty?, p.origin))));
            }
            _ => {}
        }
        let name = item.name.map_or("", |n| n.text);
        self.label = format!("{word} {name}");
        let mut failed = None;
        for (t, at) in written {
            if let Err(TypeError::Unknown { name, start, end }) = self.syms_here().resolve_type(t) {
                failed = Some(self.unknown_type(name, super::casts::span_at(at, start, end)));
            }
        }
        if failed.is_some() {
            self.unknown_types_at.insert(item.origin);
        }
        failed.map_or(Ok(()), Err)
    }
}
