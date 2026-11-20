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
use crate::nearest::Takes;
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
        // Only an imported name can be ambiguous; the span, whose column is
        // counted along its line, is made only for one (review rv157 F1: a
        // union of thousands of variants on one line went quadratic).
        if self.syms_here().def(head.text) != Some(crate::symbols::Def::Imported) {
            return None;
        }
        let span = self.files[at.file.0 as usize].span(head.token.start, head.token.end());
        let d = self.syms_here().ambiguous_use(head.text, span)?;
        self.report_moved(vec![d]);
        Some(Reported::issued())
    }

    /// D-UNKNOWN-NAME for `name`, a pool's kind at `at`, with the kinds
    /// nearest in spelling and the `use` that would declare it as remedy
    /// and fix where one would (nearest.rs ▸ missing_use_fix, as today's
    /// checker gives it).
    pub(super) fn unknown_type(&mut self, name: &str, at: Origin) -> Reported {
        self.unknown_type_near(name, at, &[], Takes::Kind)
    }

    /// [`Self::unknown_type`], naming the names nearest in spelling of the
    /// kind the position `takes`, `locals` among them where a local can
    /// stand, as a value's name does (resolve/mod.rs ▸
    /// unknown_diagnostic).
    fn unknown_type_near(
        &mut self,
        name: &str,
        at: Origin,
        locals: &[&str],
        takes: Takes,
    ) -> Reported {
        let syms = self.syms_here();
        let parse = &self.files[at.file.0 as usize];
        let range = (at.span.start as usize, at.span.end as usize);
        let locals = locals.iter().copied();
        let d = crate::nearest::unknown_name_at(syms, parse, name, takes, locals, range);
        // Moved from the walk (typed_index.rs ▸ undeclared_type_head): kept
        // beside any other error.
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// D-UNKNOWN-NAME where written type `t`, at `at`, has `name` at
    /// `head` for its head, which names nothing: `f.Index` with `f` a field
    /// of `fields` says a typed index is of a top-level array, over the
    /// whole type (rulings ▸ Forty-eighth round 25); any other names the
    /// nearest of the declared names and `locals`.
    pub(super) fn undeclared_type(
        &mut self,
        t: TypeRef<'a>,
        (name, head): (&str, Origin),
        at: Origin,
        fields: &[crate::symbols::FieldSig<'_>],
        locals: &[&str],
    ) -> Reported {
        use ldh_syntax::ast::TypeShape;
        let index = matches!(
            t.shape(),
            TypeShape::Named { path, .. }
                if path.len() == 2 && path[0].text == name && path[1].text == "Index"
        );
        let Some(field) = fields.iter().find(|f| f.name == name).filter(|_| index) else {
            // A path of one name is a type; a longer one's head qualifies.
            let one = matches!(t.shape(), TypeShape::Named { path, .. } if path.len() == 1);
            let takes = if one { Takes::Type } else { Takes::Any };
            return self.unknown_type_near(name, head, locals, takes);
        };
        // An array field's index is a plain integer by its length.
        let int = match &field.ty {
            crate::ty::Ty::Array(_, Some(n)) => crate::array_types::index_int(*n),
            _ => crate::ty::IntTy::U8,
        };
        let (start, end) = t.syntax().range();
        let whole = super::casts::span_at(at, start, end);
        let written = t.syntax().text().trim_end_matches('?');
        let d = self
            .catalog_also(Code::UnknownName, whole, &[("name", written)])
            .with_remedy(format!(
                "a typed index is of a top-level array, and {name} is none: use {int}"
            ));
        self.report_moved(vec![d]);
        Reported::issued()
    }

    /// The fields of the actor or scene the frame's body belongs to, and
    /// the names of its parameters and of the locals bound so far: what
    /// the walk's scope held at a local's written type.
    pub(super) fn body_names(&self) -> (Vec<crate::symbols::FieldSig<'a>>, Vec<String>) {
        use ldh_ir::ast::Owner;
        let syms = self.decls.syms;
        let fields = match self.frame.owner {
            Some(Owner::Kind(k)) => syms
                .kinds
                .get(self.decls.kinds.name(k.0))
                .map(|k| &k.fields),
            Some(Owner::Scene(s)) => syms.scenes.get(self.decls.scenes.name(s.0)),
            None => None,
        };
        let params = self.frame.param_names.iter().map(|(n, _)| n.clone());
        let locals = self.frame.decl_locals.iter().flatten();
        let names = params.chain(locals.filter_map(|l| l.name.clone()));
        (fields.cloned().unwrap_or_default(), names.collect())
    }

    /// The fields of `item`, an actor or a scene, which its fields' written
    /// types may name as `f.Index`.
    fn item_fields(&self, item: &Item<'a>) -> Vec<crate::symbols::FieldSig<'a>> {
        let syms = self.decls.syms;
        let name = item.name.map_or("", |n| n.text);
        let fields = match item.kind {
            ItemKind::Actor => syms.kinds.get(name).map(|k| &k.fields),
            ItemKind::Scene => syms.scenes.get(name),
            _ => None,
        };
        fields.cloned().unwrap_or_default()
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
        let fields = self.item_fields(item);
        let mut failed = None;
        for (t, at) in written {
            failed = self.declared_type(t, at, &fields).err().or(failed);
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
    fn declared_type(
        &mut self,
        t: TypeRef<'a>,
        at: Origin,
        fields: &[crate::symbols::FieldSig<'_>],
    ) -> Result<(), Reported> {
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
                let head = (name, super::casts::span_at(at, start, end));
                Err(self.undeclared_type(t, head, at, fields, &[]))
            }
            Err(TypeError::OptionalValue { text, start, end }) => {
                let at = super::casts::span_at(at, start, end);
                let d = self.catalog(Code::OptionalValue, at, &[("ty", text)]);
                Err(self.report(d))
            }
        }
    }
}
