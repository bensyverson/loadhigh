//! The checks of declarations alone, which need no expression type: a CST
//! post-pass after the walk (question 428 (c); design part 12 ▸ Where the
//! checks no judge owns live). D-MEMBER-TWICE for a declaration's members
//! (a record's, union's, variant's, protocol's, enum's, owner's, game's
//! fields and a callable's parameters), D-SHADOWS-BUILTIN for a top-level
//! binding or an owner's field, D-INOUT-IN-TASK, W-TASK-COPIES-ARG,
//! D-PROTOCOL-FIELD-MISSING, D-UNKNOWN-TARGET, D-SRAM-SIZE, D-ROM-LAYOUT,
//! D-TABLE-PAYLOAD-UNION, D-RNG-SEED-ZERO, D-SAVED-REFERENCE and
//! D-UNKNOWN-FRAME for a sprite's animation list (looks.rs ▸ anim_frames);
//! a sprite's part names are decl_items.rs's, with a manifest's. Each keeps
//! the walk's wording, span and item.
//! D-TYPE-HOLDS-ITSELF reads the whole program's records and unions at
//! once, since a cycle may cross files (holds_itself.rs), as does
//! D-TYPE-TOO-BIG, since a size may (type_size.rs; its types written in
//! place are judged item by item, under each file's symbols), and
//! D-NO-SAVE-RAM the manifest's `rom:` against every file (save_ram.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Binding, Item, ItemKind, Name, Node};

use crate::builtins;
use crate::program::CheckedProgram;
use crate::symbols::{Def, Symbols};
use crate::ty::Ty;

/// Every declaration-level diagnostic of `program`. An item refused for a
/// name an earlier item declared is not read (declared_twice.rs), as the
/// walk never read one; each file sees the symbols its own `use` lines
/// give it (use_scope.rs).
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut too_big = crate::type_size::TooBig::new(program);
    for (i, parse) in program.files.iter().enumerate() {
        let own = crate::use_scope::file_symbols(&program.symbols, program.files, i);
        let syms = own.as_deref().unwrap_or(&program.symbols);
        let mut decls = Decls {
            syms,
            parse,
            label: String::new(),
            out: &mut out,
        };
        for item in parse.file().items() {
            if !syms.refused(&item) {
                let before = decls.out.len();
                decls.item(&item);
                too_big.written(syms, parse, &item, decls.out);
                crate::task_copy::copies_of_too_big(decls.out, before);
                crate::empty_index::written(syms, parse, &item, decls.out);
            }
        }
    }
    out.extend(crate::holds_itself::check(program));
    out.extend(too_big.declared(program));
    out.extend(crate::save_ram::check(program));
    out
}

/// The post-pass over one file: its symbols, and the item being read, as
/// a diagnostic's item names it (`record P`).
pub(crate) struct Decls<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub parse: &'a Parse,
    pub label: String,
    pub out: &'s mut Vec<Diagnostic>,
}

impl<'a> Decls<'a, '_> {
    /// Reports `code` over `start..end` in the item being read, filling
    /// 08's template with `args`.
    pub fn report(&mut self, code: Code, start: usize, end: usize, args: &[(&str, &str)]) {
        let d = Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes")
            .with_item(self.label.clone());
        self.out.push(d);
    }

    /// Pushes `d`, made elsewhere, in the item being read.
    pub fn push(&mut self, d: Diagnostic) {
        self.out.push(d.with_item(self.label.clone()));
    }

    fn item(&mut self, item: &Item<'a>) {
        let name = item.name().map_or("", |n| n.text);
        match item.kind {
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task => self.callable(item, name),
            ItemKind::Actor => {
                self.label = format!("actor {name}");
                self.conformance(item, name);
                self.owner_fields(item, true);
                self.hit_kinds(item);
            }
            ItemKind::Scene => {
                self.label = format!("scene {name}");
                self.owner_fields(item, false);
                self.hit_kinds(item);
            }
            ItemKind::Test => {
                self.label = format!("test {name}");
                self.test_scene(item);
                self.test_seed_zero(item);
                self.test_sav_absolute(item);
            }
            ItemKind::Record => {
                self.label = format!("record {name}");
                let fields: Vec<_> = item.record_fields().filter_map(|f| f.name()).collect();
                self.names_twice(&fields, &format!("record {name}"));
            }
            ItemKind::Union => {
                self.label = format!("union {name}");
                let variants: Vec<_> = item.variants().iter().filter_map(|v| v.name()).collect();
                self.names_twice(&variants, &format!("union {name}"));
                for v in item.variants() {
                    let fields: Vec<_> = v.fields().filter_map(|f| f.name()).collect();
                    let variant = v.name().map_or("", |n| n.text);
                    self.names_twice(&fields, &format!("variant {variant} of union {name}"));
                }
            }
            ItemKind::Protocol => {
                self.label = format!("protocol {name}");
                let fields: Vec<_> = item
                    .proto_fields()
                    .iter()
                    .filter_map(|f| f.name())
                    .collect();
                self.names_twice(&fields, &format!("protocol {name}"));
                // A protocol's field exists only to be declared by a kind,
                // so it obeys the kind's rule (question 521 (a)).
                for n in &fields {
                    if guards(n.text, true) {
                        let decl = format!("field {}", n.text);
                        self.report(
                            Code::ShadowsBuiltin,
                            n.token.start,
                            n.token.end(),
                            &[("decl", &decl), ("name", n.text)],
                        );
                    }
                }
            }
            ItemKind::Table => {
                self.label = format!("table {name}");
                self.table_columns(item, name);
            }
            ItemKind::Var | ItemKind::Const => self.top_binding(item, name),
            ItemKind::Game => {
                self.label = format!("game {name}");
                self.game_target(item, name);
                self.game_edition_unit(item, name);
                self.game_rom(item);
                self.game_sram(item);
                self.game_title(item);
                let fields = crate::check_sources::field_names(item);
                self.names_twice(&fields, &format!("game {name}"));
            }
            ItemKind::Sprite => {
                self.label = format!("sprite {name}");
                self.part_names(item, name);
                self.part_shifts(item, name);
                for d in crate::looks::anim_frames(self.syms, self.parse, item, name) {
                    self.push(d);
                }
            }
            ItemKind::Event => {
                self.label = format!("event {name}");
                let values: Vec<_> = item.event_payload().filter_map(|p| p.name()).collect();
                self.names_twice(&values, &format!("event {name}"));
            }
            ItemKind::Enum => {
                self.label = format!("enum {name}");
                self.names_twice(&item.enum_members(), &format!("enum {name}"));
            }
            // Names no item, as the walk's did not.
            ItemKind::Use => {
                let diags = crate::imports::use_names(self.syms, self.parse, item);
                self.out.extend(diags);
            }
            ItemKind::Rng => {
                self.label = format!("rng {name}");
                self.rng_seed(item, name);
            }
            _ => {}
        }
    }

    /// D-MEMBER-TWICE at each of `names` an earlier one repeats, in
    /// `owner` (`enum Dir`, `union Act`, `record Point`, `part hat of
    /// sprite lead`).
    pub fn names_twice(&mut self, names: &[Name<'a>], owner: &str) {
        // A set, not a scan of the earlier names: a union may have many
        // thousands of variants (review rv157 F1).
        let mut seen = std::collections::HashSet::with_capacity(names.len());
        for n in names {
            if !seen.insert(n.text) {
                self.report(
                    Code::MemberTwice,
                    n.token.start,
                    n.token.end(),
                    &[("member", n.text), ("owner", owner)],
                );
            }
        }
    }

    /// A callable's parameters named twice (`_` is a discard, and may
    /// repeat: rulings ▸ Fortieth round 11), and D-INOUT-IN-TASK at each
    /// `inout` parameter of a task.
    fn callable(&mut self, item: &Item<'a>, name: &'a str) {
        let Some(c) = item.callable() else { return };
        let def = self.syms.def(name).unwrap_or(Def::Proc);
        let word = match def {
            Def::Fn => "fn",
            Def::Task => "task",
            _ => "proc",
        };
        self.label = format!("{word} {name}");
        let params: Vec<_> = c
            .params()
            .filter_map(|p| p.name())
            .filter(|n| n.text != "_")
            .collect();
        self.names_twice(&params, &format!("the parameters of {word} {name}"));
        if def != Def::Task {
            return;
        }
        for p in c.params() {
            let Some(pname) = p.name() else { continue };
            if !p.is_inout()
                && let Some(d) = crate::task_copy::task_copy(self.syms, self.parse, name, p)
            {
                self.push(d);
            }
            if p.is_inout() {
                let tytext = p.ty().map_or("", |t| t.syntax().text());
                let (start, end) = p.syntax().range();
                self.report(
                    Code::InoutInTask,
                    start,
                    end,
                    &[("task", name), ("param", pname.text), ("ty", tytext)],
                );
            }
        }
    }

    /// D-PROTOCOL-FIELD-MISSING: a conformer declares every protocol field
    /// with the protocol's type. A protocol name two modules bring in is
    /// D-AMBIGUOUS-NAME, a use of the name (03 Revision 38; review rv52
    /// F5); one that names nothing is D-UNKNOWN-NAME, moved here from the
    /// walk (question 428 (c)).
    fn conformance(&mut self, item: &Item<'a>, kind: &'a str) {
        let Some(sig) = self.syms.kinds.get(kind) else {
            return;
        };
        for proto in item.conforms() {
            let named = self.syms.imported_type(proto.text).unwrap_or(proto.text);
            let Some(fields) = self.syms.protocols.get(named) else {
                let at = (proto.token.start, proto.token.end());
                let span = self.parse.span(at.0, at.1);
                if let Some(d) = self.syms.ambiguous_use(proto.text, span) {
                    self.push(d);
                } else if self.syms.def(proto.text).is_none() {
                    let d = crate::nearest::unknown_name_at(
                        self.syms,
                        self.parse,
                        proto.text,
                        crate::nearest::Takes::Protocol,
                        std::iter::empty(),
                        at,
                    );
                    self.push(d);
                }
                continue;
            };
            for f in fields {
                let has = sig.fields.iter().any(|k| {
                    k.name == f.name && (k.ty == f.ty || !k.ty.is_known() || !f.ty.is_known())
                });
                if !has {
                    let name = item.name().expect("a named actor");
                    let ty = f.ty.to_string();
                    let d = Diagnostic::from_catalog(
                        Code::ProtocolFieldMissing,
                        self.parse.span(name.token.start, name.token.end()),
                        &[
                            ("actor", kind),
                            ("protocol", named),
                            ("field", f.name),
                            ("ty", &ty),
                        ],
                    )
                    .expect("08's template, filled with its holes");
                    // The field declared with its type's zero value, where
                    // no field of its name stands (diagnostics audit ▸
                    // Part 1).
                    let named_twice = sig.fields.iter().any(|k| k.name == f.name);
                    let zero = matches!(
                        f.ty,
                        Ty::Bool | Ty::Int(_) | Ty::Fx | Ty::Px | Ty::V2 | Ty::Vel2 | Ty::Record(_)
                    );
                    let d = if zero && !named_twice {
                        let field = format!("{}: {ty}", f.name);
                        crate::insertion::first_in_body(
                            d,
                            self.parse,
                            item,
                            name.token.end(),
                            &field,
                        )
                    } else {
                        d
                    };
                    self.push(d);
                }
            }
        }
    }

    /// An actor's or a scene's fields named twice, and D-SHADOWS-BUILTIN
    /// at each named like a built-in it would hide: an owner's bodies read
    /// its fields bare, so `ticks: u16 = 0` hides the global `ticks` there,
    /// and in an actor (`actor`) `pos: v2` its own `pos` (rulings ▸
    /// Twenty-ninth round 10). A record's field is reached through a dot
    /// and hides nothing (question 271). A field a protocol the kind
    /// conforms to requires is that protocol's D-SHADOWS-BUILTIN, seen
    /// again (question 521 (a)).
    fn owner_fields(&mut self, item: &Item<'a>, actor: bool) {
        let fields: Vec<_> = item.fields().iter().filter_map(|f| f.name()).collect();
        let label = self.label.clone();
        self.names_twice(&fields, &label);
        let required = |field: &str| {
            item.conforms().iter().any(|p| {
                let named = self.syms.imported_type(p.text).unwrap_or(p.text);
                self.syms
                    .protocols
                    .get(named)
                    .is_some_and(|fs| fs.iter().any(|f| f.name == field))
            })
        };
        for n in &fields {
            if guards(n.text, actor) && !required(n.text) {
                let decl = format!("field {}", n.text);
                self.report(
                    Code::ShadowsBuiltin,
                    n.token.start,
                    n.token.end(),
                    &[("decl", &decl), ("name", n.text)],
                );
            }
        }
    }

    /// D-SHADOWS-BUILTIN at a top-level `var` or `let` named like a
    /// global built-in, and D-SAVED-REFERENCE at a `var … saved` whose
    /// written type holds an actor reference anywhere.
    fn top_binding(&mut self, item: &Item<'a>, name: &str) {
        let keyword = if item.kind == ItemKind::Var {
            "var"
        } else {
            "let"
        };
        self.label = format!("{keyword} {name}");
        let Some(binding) = item.binding() else {
            return;
        };
        let Some(n) = binding.name() else {
            return;
        };
        if guards(n.text, false) {
            let decl = format!("{keyword} {}", n.text);
            self.report(
                Code::ShadowsBuiltin,
                n.token.start,
                n.token.end(),
                &[("decl", &decl), ("name", n.text)],
            );
        }
        if item.kind == ItemKind::Var && binding.is_saved() {
            self.saved_reference(binding, n);
        }
    }

    /// D-SAVED-REFERENCE at a `var … saved` whose written type is or
    /// holds an actor reference anywhere (question 727 (a)): a reference
    /// made before a scene start reads `none` (04 §3 ▸ Lifecycle,
    /// Revision 560), and a power-on is one, so a reference brought back
    /// by `restore` or kept across a power cycle is always `none`.
    fn saved_reference(&mut self, binding: Binding<'a>, name: Name<'a>) {
        let Some(written) = binding.ty() else {
            return;
        };
        let Ok(ty) = self.syms.resolve_type(written) else {
            return;
        };
        if !holds_ref(self.syms, &ty) {
            return;
        }
        let place = format!("var {}: {}", name.text, written.syntax().text());
        self.report(
            Code::SavedReference,
            name.token.start,
            name.token.end(),
            &[("place", &place)],
        );
    }

    /// D-TABLE-PAYLOAD-UNION at each column of a union with a payload,
    /// since a cell takes no call (rulings ▸ Fortieth round 13). The walk
    /// still types the cells, quietly under such a column (table.rs).
    fn table_columns(&mut self, item: &Item<'a>, name: &str) {
        let record = item.table_type().map(|t| t.syntax().text());
        let fields = record.and_then(|r| self.syms.records.get(r));
        for c in item.table_columns() {
            let ty = fields
                .iter()
                .copied()
                .flatten()
                .find(|f| f.name == c.text)
                .map_or(Ty::Unknown, |f| f.ty.clone());
            if let Ty::Union(u) = &ty
                && union_has_payload(self.syms, u)
            {
                let tytext = ty.to_string();
                self.report(
                    Code::TablePayloadUnion,
                    c.token.start,
                    c.token.end(),
                    &[("column", c.text), ("table", name), ("ty", &tytext)],
                );
            }
        }
    }

    /// `rng name seeded N`'s seed: D-RNG-SEED-ZERO for 0, which would never
    /// change (rulings ▸ Twenty-eighth round 7); past a `u16` it is the
    /// elaborator's D-LITERAL-RANGE (test_seeds.rs). None written is
    /// D-RNG-UNSEEDED, at the name, its fix inserting ` seeded 1` (rulings
    /// ▸ Hundred-thirteenth round 2, question 918 (a)).
    fn rng_seed(&mut self, item: &Item<'a>, name: &str) {
        let node = Node::new(item.syntax(), item.source_text());
        let source = item.source_text();
        // `seeded` is no reserved word, so a stream may be named it: the
        // seed word is the one after the name (`rng seeded seeded 5`).
        if let Some(at) = item.name()
            && !item
                .item_words()
                .iter()
                .any(|w| w.token.start > at.token.start && w.text == "seeded")
        {
            let end = at.token.end();
            let d = Diagnostic::from_catalog(
                Code::RngUnseeded,
                self.parse.span(at.token.start, end),
                &[("stream", name)],
            )
            .expect("08's template, filled with its holes")
            .with_fix(self.parse.span(end, end), "", " seeded 1")
            .expect("D-RNG-UNSEEDED is fixable");
            self.push(d);
            return;
        }
        let seed = node.tokens().find(|t| t.kind == TokenKind::Int);
        if let Some(t) = seed
            && t.text(source).bytes().all(|b| b == b'0')
        {
            let span = self.parse.span(t.start, t.end());
            let d = Diagnostic::from_catalog(Code::RngSeedZero, span.clone(), &[("stream", name)])
                .expect("08's template, filled with its holes");
            self.push(crate::test_seed_zero::seed_1(d, span, t.text(source)));
        }
    }

    /// D-SAV-ABSOLUTE at each `sav` of test `item` whose path is absolute
    /// (rulings ▸ Hundred-twenty-eighth round 4; a test's statements stand
    /// only at the top of its block, as `test_seed_zero` reads).
    fn test_sav_absolute(&mut self, item: &Item<'a>) {
        for s in item.script() {
            let node = s.syntax();
            let sav = node.words().next().map(|w| w.text) == Some("sav");
            if s.kind() != ldh_syntax::ast::StmtKind::Test || !sav {
                continue;
            }
            let Some(t) = node.tokens().find(|t| t.kind == TokenKind::String) else {
                continue;
            };
            let path = crate::sav_absolute::value(t.text(node.source));
            if let Some(d) =
                crate::sav_absolute::diagnostic(self.parse.span(t.start, t.end()), &path)
            {
                self.push(d);
            }
        }
    }

    /// D-RNG-SEED-ZERO at each `seed 0` among test `item`'s statements
    /// (rulings ▸ Seventy-first round 2). A test's statements stand only
    /// at the top of its block (02; the parser's `test_block`), so its
    /// script is all there is to read.
    fn test_seed_zero(&mut self, item: &Item<'a>) {
        for s in item.script() {
            let node = s.syntax();
            let seed = node.words().next().map(|w| w.text) == Some("seed");
            if s.kind() != ldh_syntax::ast::StmtKind::Test || !seed {
                continue;
            }
            let Some(t) = node.tokens().find(|t| t.kind == TokenKind::Int) else {
                continue;
            };
            if crate::expr::parse_int(t.text(node.source)) == Some(0) {
                let d = crate::test_seed_zero::diagnostic(
                    self.parse.span(t.start, t.end()),
                    t.text(node.source),
                );
                self.push(d);
            }
        }
    }
}

/// Whether a declaration named `name` would hide a built-in: a global one
/// anywhere, an actor's own only in an actor (`actor`).
fn guards(name: &str, actor: bool) -> bool {
    builtins::GLOBAL_GUARDED.contains(&name) || (actor && builtins::OWNER_GUARDED.contains(&name))
}

/// Whether a value of type `ty` is or holds an actor reference anywhere:
/// itself, an optional, an array's or a ring's element, a record's field
/// at any depth, or a union's variant payload. An explicit stack, as the
/// checker's recursions have a stack budget, and a set of the records and
/// unions already read, since one may hold itself (D-TYPE-HOLDS-ITSELF).
fn holds_ref<'p, 's>(syms: &'s Symbols<'p>, ty: &'s Ty) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut work = vec![ty];
    while let Some(ty) = work.pop() {
        match ty {
            Ty::Kind(_) | Ty::Protocol(_) => return true,
            Ty::Optional(inner) | Ty::Array(inner, _) | Ty::Ring(inner, _) => work.push(inner),
            Ty::Record(name) => {
                if seen.insert(name.as_str())
                    && let Some(fields) = syms.records.get(name.as_str())
                {
                    work.extend(fields.iter().map(|f| &f.ty));
                }
            }
            Ty::Union(name) => {
                if seen.insert(name.as_str())
                    && let Some(variants) = syms.unions.get(name.as_str())
                {
                    for v in variants {
                        work.extend(v.fields.iter().map(|f| &f.ty));
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether union `u` has a variant with a payload.
fn union_has_payload(syms: &Symbols<'_>, u: &str) -> bool {
    syms.unions
        .get(u)
        .is_some_and(|vs| vs.iter().any(|v| !v.fields.is_empty()))
}
