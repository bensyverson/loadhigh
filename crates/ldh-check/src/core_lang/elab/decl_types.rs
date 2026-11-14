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

    /// D-AMBIGUOUS-NAME where written type `t`, in `at`'s file, is one name
    /// two modules bring in (`Cell` from std.grid and std.topdown; 03
    /// Revision 38), a use of the name as a value's is: moved from the
    /// walk (check.rs ▸ resolve_type; question 428 (c)).
    pub(super) fn ambiguous_type(&mut self, t: TypeRef<'a>, at: Origin) -> Option<Reported> {
        use ldh_syntax::ast::TypeShape;
        let path = match t.shape() {
            TypeShape::Named { path, .. } => path,
            // An element's type is a written type too (review rv84a F6).
            TypeShape::Array { elem, .. } | TypeShape::Ring { elem, .. } => {
                return self.ambiguous_type(elem, at);
            }
            _ => return None,
        };
        let [head] = path.as_slice() else {
            return None;
        };
        let span = self.files[at.file.0 as usize].span(head.token.start, head.token.end());
        let d = self.syms_here().ambiguous_use(head.text, span)?;
        self.report_moved(vec![d]);
        Some(Reported::issued())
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
    /// parameter's, a result's, a top-level binding's, a field's, a
    /// protocol's field's and a union variant's payload field's; review
    /// rv63 F10) that names nothing in its file, and D-OPTIONAL-VALUE for
    /// one written `T?` on a value type, as today's checker resolves each
    /// (check.rs ▸ resolve_type), before the item is elaborated against the
    /// program's facts.
    pub(super) fn declared_types(&mut self, item: &Item<'a>) -> Result<(), Reported> {
        let word = match item.kind {
            ItemKind::Fn => "fn",
            ItemKind::Task => "task",
            ItemKind::Proc => "proc",
            ItemKind::Var => "var",
            ItemKind::Const => "let",
            ItemKind::Record => "record",
            ItemKind::Union => "union",
            ItemKind::Protocol => "protocol",
            ItemKind::Actor => "actor",
            ItemKind::Scene => "scene",
            ItemKind::Event => "event",
            ItemKind::Rng => return self.rng_seed_range(item),
            _ => return Ok(()),
        };
        let mut written: Vec<(TypeRef<'a>, Origin)> = Vec::new();
        match &item.body {
            ItemBody::Callable { params, ret, .. } => {
                written.extend(params.iter().filter_map(|p| Some((p.ty?, p.origin))));
                written.extend(ret.map(|t| (t, item.origin)));
            }
            ItemBody::Binding { ty, .. } => written.extend(ty.map(|t| (t, item.origin))),
            ItemBody::Owner { fields, .. }
            | ItemBody::Record { fields }
            | ItemBody::Event { payload: fields } => {
                written.extend(fields.iter().filter_map(|p| Some((p.ty?, p.origin))));
            }
            ItemBody::Union { variants } => {
                let fields = variants.iter().flat_map(|(_, fs)| fs);
                written.extend(fields.filter_map(|p| Some((p.ty?, p.origin))));
            }
            ItemBody::Other if item.kind == ItemKind::Protocol => {
                let fields = self.protocol_fields(item.origin);
                written.extend(fields.into_iter().map(|(_, _, _, t)| (t, item.origin)));
            }
            _ => {}
        }
        let name = item.name.map_or("", |n| n.text);
        self.label = format!("{word} {name}");
        let mut failed = None;
        for (t, at) in written {
            failed = self.declared_type(t, at).err().or(failed);
        }
        if failed.is_some() {
            self.refused_decls_at
                .insert((item.origin.file, item.origin.span));
        }
        failed.map_or(Ok(()), Err)
    }

    /// D-UNKNOWN-NAME or D-OPTIONAL-VALUE where written type `t`, of the
    /// file `at` is in, does not resolve there (casts.rs ▸ written_type's
    /// words).
    fn declared_type(&mut self, t: TypeRef<'a>, at: Origin) -> Result<(), Reported> {
        if let Some(why) = self.ambiguous_type(t, at) {
            return Err(why);
        }
        match self.syms_here().resolve_type(t) {
            // A length no type holds is reported here, and the declaration
            // goes on as one whose written type failed: poison at its uses,
            // its value typed alone (Revision 65), the gap it leaves silent
            // beside this error.
            Ok(_) => {
                let _ = self.overlong_length(t, at);
                Ok(())
            }
            Err(TypeError::Unknown { name, start, end }) => {
                Err(self.unknown_type(name, super::casts::span_at(at, start, end)))
            }
            Err(TypeError::OptionalValue { text, start, end }) => {
                let at = super::casts::span_at(at, start, end);
                let d = self.catalog(Code::OptionalValue, at, &[("ty", text)]);
                Err(self.report(d))
            }
        }
    }
}
