//! The items: callables, owners (actors and scenes) with their fields and
//! handlers, tests and top-level bindings, and the item-level rule
//! D-PROTOCOL-FIELD-MISSING.

use ldh_diag::Code;
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Handler, Item, ItemKind, Node};

use crate::check::{Checker, Local, LocalKind, Owner};
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Checks `item`, unless it is refused for a name an earlier item
    /// declared (D-MEMBER-TWICE, declared_twice.rs): its body would be read
    /// against the first declaration's signature, so it is checked once
    /// renamed (review rv19 L2).
    pub fn item(&mut self, item: &Item<'a>) {
        if self.syms.refused(item) {
            return;
        }
        let name = item.name().map_or("", |n| n.text);
        self.guarded.clear();
        self.spawned.clear();
        self.reset_scopes();
        self.scan_literal_writes(item);
        match item.kind {
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task => self.callable(item, name),
            ItemKind::Actor => {
                self.owner = Owner::Actor(name);
                self.label = format!("actor {name}");
                self.conformance(item, name);
                self.owner_body(item);
            }
            ItemKind::Scene => {
                self.owner = Owner::Scene(name);
                self.label = format!("scene {name}");
                self.owner_body(item);
            }
            ItemKind::Test => {
                let words = item.item_words();
                let scene_name = words
                    .iter()
                    .position(|w| w.text == "in")
                    .and_then(|i| words.get(i + 1))
                    .copied();
                self.owner = Owner::Test(scene_name.map(|w| w.text));
                self.label = format!("test {name}");
                self.test_scene(scene_name);
                self.test_seed_zero(item);
                for s in item.script() {
                    self.stmt(s);
                }
            }
            ItemKind::Record => {
                self.owner = Owner::Top;
                self.label = format!("record {name}");
                let fields: Vec<_> = item.record_fields().filter_map(|f| f.name()).collect();
                self.names_twice(&fields, &format!("record {name}"));
                self.record_defaults(item);
            }
            ItemKind::Union => {
                self.owner = Owner::Top;
                self.label = format!("union {name}");
                let variants: Vec<_> = item.variants().iter().filter_map(|v| v.name()).collect();
                self.names_twice(&variants, &format!("union {name}"));
                for v in item.variants() {
                    let fields: Vec<_> = v.fields().filter_map(|f| f.name()).collect();
                    let variant = v.name().map_or("", |n| n.text);
                    self.names_twice(&fields, &format!("variant {variant} of union {name}"));
                }
                self.pool_member_fields(item);
            }
            ItemKind::Protocol => {
                self.owner = Owner::Top;
                self.label = format!("protocol {name}");
                let fields: Vec<_> = item
                    .proto_fields()
                    .iter()
                    .filter_map(|f| f.name())
                    .collect();
                self.names_twice(&fields, &format!("protocol {name}"));
                self.pool_member_fields(item);
            }
            ItemKind::Table => self.table(item, name),
            ItemKind::Map => self.map_tiles_option(item),
            ItemKind::Use => self.use_path(item),
            ItemKind::Var | ItemKind::Const => {
                self.owner = Owner::Top;
                let keyword = if item.kind == ItemKind::Var {
                    "var"
                } else {
                    "let"
                };
                self.label = format!("{keyword} {name}");
                let b = item.binding().expect("a binding");
                if let Some(n) = b.name()
                    && self.guards(n.text)
                {
                    let decl = format!("{keyword} {}", n.text);
                    self.report(
                        Code::ShadowsBuiltin,
                        n.token.start,
                        n.token.end(),
                        &[("decl", &decl), ("name", n.text)],
                    );
                }
                let ty = b.ty().map(|t| self.resolve_type(t));
                self.top_let = item.kind == ItemKind::Const;
                let v = self.initializer(keyword, b.name(), ty.as_ref(), b.init());
                self.top_let = false;
                if let (Some(init), ItemKind::Const) = (b.init(), item.kind) {
                    self.constant_overflow(init, name);
                }
                if let (Some(init), Some(ty)) = (b.init(), ty) {
                    self.check_value(
                        &ty,
                        &v,
                        init,
                        keyword,
                        name,
                        Node::new(item.syntax(), item.source_text()),
                    );
                }
            }
            ItemKind::Game => {
                self.owner = Owner::Top;
                self.label = format!("game {name}");
                self.game_target(item, name);
                self.game_sram(item);
                let fields = crate::check_sources::field_names(item);
                self.names_twice(&fields, &format!("game {name}"));
            }
            ItemKind::Sprite => {
                self.owner = Owner::Top;
                self.label = format!("sprite {name}");
                self.part_names(item, name);
                self.anim_frames(item, name);
            }
            ItemKind::Raster => {
                self.owner = Owner::Top;
                self.label = format!("raster {name}");
                self.band_values(item, name);
            }
            ItemKind::Enum => {
                self.owner = Owner::Top;
                self.label = format!("enum {name}");
                self.names_twice(&item.enum_members(), &format!("enum {name}"));
            }
            ItemKind::Rng => {
                self.owner = Owner::Top;
                self.label = format!("rng {name}");
                self.rng_seed(item, name);
            }
            _ => {}
        }
        self.pop();
    }

    /// D-UNKNOWN-TARGET, in its second wording: manifest `game`'s `target:`
    /// names no target this toolchain builds (rulings ▸ Twenty-ninth round
    /// 5).
    fn game_target(&mut self, game: &Item<'a>, name: &str) {
        let Some(value) = crate::check_sources::target_value(game) else {
            return;
        };
        let written = value.text().trim();
        if written.parse::<ldh_target::Target>().is_ok() {
            return;
        }
        let targets: Vec<&str> = ldh_target::Target::ALL.iter().map(|t| t.name()).collect();
        let (start, end) = value.range();
        let d = ldh_diag::Diagnostic::from_catalog_also(
            Code::UnknownTarget,
            self.parse.span(start, end),
            &[
                ("kind", "game"),
                ("name", name),
                ("target", written),
                ("valid", &targets.join(", ")),
            ],
        )
        .expect("08's second wording for D-UNKNOWN-TARGET")
        .with_item(self.label.clone());
        self.out.diags.push(d);
    }

    /// D-SRAM-SIZE: manifest `game`'s `sram:` is not a byte count from the
    /// sizes its target's cartridge offers (rulings ▸ Forty-second round 2).
    /// A value the parser stopped inside (`sram: 8k`, a syntax error at
    /// `k`) is not judged: its syntax error is the one diagnostic.
    fn game_sram(&mut self, game: &Item<'a>) {
        let Some(value) = crate::check_sources::field_value(game, "sram") else {
            return;
        };
        if !crate::check_sources::field_closed(game, "sram") {
            return;
        }
        let written = value.text().trim();
        // The manifest's own target where it names one this toolchain
        // builds; an unknown one is D-UNKNOWN-TARGET's, and the default's
        // sizes stand in.
        let target = crate::check_sources::target_value(game)
            .and_then(|v| v.text().trim().parse::<ldh_target::Target>().ok())
            .unwrap_or(crate::check_sources::DEFAULT_TARGET);
        let profile = target.profile();
        if crate::expr::parse_int(written)
            .is_some_and(|n| u32::try_from(n).is_ok_and(|n| profile.sram_sizes.contains(&n)))
        {
            return;
        }
        let sizes: Vec<String> = profile.sram_sizes.iter().map(u32::to_string).collect();
        let (start, end) = value.range();
        self.report(
            Code::SramSize,
            start,
            end,
            &[
                ("value", written),
                ("target", profile.target.name()),
                ("sizes", &sizes.join(", ")),
            ],
        );
    }

    /// D-RNG-SEED-ZERO: `rng name seeded 0`, which would never change
    /// (rulings ▸ Twenty-eighth round 7).
    fn rng_seed(&mut self, item: &Item<'a>, name: &str) {
        let node = Node::new(item.syntax(), item.source_text());
        let source = item.source_text();
        let seed = node.tokens().find(|t| t.kind == TokenKind::Int);
        if let Some(t) = seed
            && t.text(source).bytes().all(|b| b == b'0')
        {
            self.report(Code::RngSeedZero, t.start, t.end(), &[("stream", name)]);
        }
    }

    fn callable(&mut self, item: &Item<'a>, name: &'a str) {
        let c = item.callable().expect("a callable");
        let def = self.syms.def(name).unwrap_or(Def::Proc);
        let word = match def {
            Def::Fn => "fn",
            Def::Task => "task",
            _ => "proc",
        };
        self.owner = Owner::Callable(name, def);
        self.label = format!("{word} {name}");
        // `_` is a discard, and may repeat (rulings ▸ Fortieth round 11).
        let params: Vec<_> = c
            .params()
            .filter_map(|p| p.name())
            .filter(|n| n.text != "_")
            .collect();
        self.names_twice(&params, &format!("the parameters of {word} {name}"));
        let types = self.param_defaults(c);
        for (p, ty) in c.params().zip(types) {
            let Some(pname) = p.name() else { continue };
            if p.is_inout() && def == Def::Task {
                let tytext = p.ty().map_or("", |t| t.syntax().text());
                self.report_at(
                    Code::InoutInTask,
                    p.syntax(),
                    &[("task", name), ("param", pname.text), ("ty", tytext)],
                );
            } else if def == Def::Task {
                self.task_copy(name, p, &ty);
            }
            let kind = LocalKind::Param {
                inout: p.is_inout(),
            };
            self.bind(
                pname,
                &format!("parameter {}", pname.text),
                Local {
                    ty,
                    kind,
                    literal: None,
                },
            );
        }
        if let Some(ret) = c.ret() {
            self.resolve_type(ret);
            let place = crate::pool_param::RESULT_PLACE;
            self.pool_written(place, name, ret.syntax().range(), ret);
        }
        if let Some(body) = c.body() {
            self.block(body);
        }
    }

    /// D-PROTOCOL-FIELD-MISSING: a conformer declares every protocol field
    /// with the protocol's type.
    fn conformance(&mut self, item: &Item<'a>, kind: &'a str) {
        let Some(sig) = self.syms.kinds.get(kind) else {
            return;
        };
        for proto in item.conforms() {
            let named = self.syms.imported_type(proto.text).unwrap_or(proto.text);
            let Some(fields) = self.syms.protocols.get(named) else {
                match self.syms.def(proto.text) {
                    None => {
                        self.report_undeclared(proto.text, proto.token.start, proto.token.end())
                    }
                    // Brought by two modules: D-AMBIGUOUS-NAME here, a use
                    // (03 Revision 38; review rv52 F5).
                    Some(crate::symbols::Def::Imported) => {
                        let _ = self.imported(proto);
                    }
                    Some(_) => {}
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
                    self.report(
                        Code::ProtocolFieldMissing,
                        name.token.start,
                        name.token.end(),
                        &[
                            ("actor", kind),
                            ("protocol", named),
                            ("field", f.name),
                            ("ty", &ty),
                        ],
                    );
                }
            }
        }
    }

    /// Each parameter's type, after its default, if any, is typed against
    /// it as a record field's default is (leaf `3gw6qr`; review rv37 F4:
    /// `proc f(k: u8 = nosuch + true)` checked clean). A default is an
    /// argument of every call that leaves it out (04 ▸ 3), so it is checked
    /// before any parameter is in scope.
    fn param_defaults(&mut self, c: ldh_syntax::ast::Callable<'a>) -> Vec<Ty> {
        let mut types = Vec::new();
        for p in c.params() {
            let ty = p.ty().map_or(Ty::Unknown, |t| self.resolve_type(t));
            if let (Some(d), Some(n)) = (p.default(), p.name()) {
                let v = self.expr_expecting(d, &ty);
                self.check_value(&ty, &v, d, "parameter", n.text, p.syntax());
            }
            types.push(ty);
        }
        types
    }

    /// A record field's default, typed against its field as an actor's or
    /// a scene's is; an array rule there is a fill (03 ▸ Arrays).
    fn record_defaults(&mut self, item: &Item<'a>) {
        for f in item.record_fields() {
            let ty = f.ty().map_or(Ty::Unknown, |t| self.resolve_type(t));
            if let (Some(t), Some(n)) = (f.ty(), f.name()) {
                let at = (n.token.start, n.token.end());
                self.pool_written(crate::pool_param::FIELD_PLACE, n.text, at, t);
            }
            if let (Some(d), Some(n)) = (f.default(), f.name()) {
                let v = self.expr_expecting(d, &ty);
                self.check_value(&ty, &v, d, "field", n.text, f.0);
            }
        }
    }

    fn owner_body(&mut self, item: &Item<'a>) {
        let fields: Vec<_> = item.fields().iter().filter_map(|f| f.name()).collect();
        let label = self.label.clone();
        self.names_twice(&fields, &label);
        self.fields_shadow_builtins(&fields);
        for f in item.fields() {
            let ty = f.ty().map_or(Ty::Unknown, |t| self.resolve_type(t));
            if let (Some(t), Some(n)) = (f.ty(), f.name()) {
                let at = (n.token.start, n.token.end());
                self.pool_written(crate::pool_param::FIELD_PLACE, n.text, at, t);
            }
            if let (Some(d), Some(n)) = (f.default(), f.name()) {
                let v = self.expr_expecting(d, &ty);
                self.check_value(&ty, &v, d, "field", n.text, f.0);
            }
        }
        let base = self.label.clone();
        for h in item.handlers() {
            self.label = format!("{base}, handler {}", h.trigger().map_or("", |t| t.0.text()));
            self.handler(h);
        }
        self.label = base;
        for s in item.script() {
            self.stmt(s);
        }
    }

    /// D-SHADOWS-BUILTIN at each of the owner's `fields` that is named like
    /// a built-in it would hide: an owner's bodies read its fields bare, so
    /// `ticks: u16 = 0` hides the global `ticks` there, and in an actor
    /// `pos: v2` its own `pos` (rulings ▸ Twenty-ninth round 10). A record's
    /// field is reached through a dot and hides nothing (question 271).
    /// Out of line, so `owner_body`'s frame stays as it was (tests/depth.rs).
    #[inline(never)]
    fn fields_shadow_builtins(&mut self, fields: &[ldh_syntax::ast::Name<'a>]) {
        for n in fields {
            if self.guards(n.text) {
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

    /// Handler `h` of actor or scene `item` alone, as `item` checks it, so
    /// the pass before the walk can type one handler again
    /// (event_types.rs). Anything else is not checked.
    pub(crate) fn owner_handler(&mut self, item: &Item<'a>, h: Handler<'a>) {
        let name = item.name().map_or("", |n| n.text);
        self.owner = match item.kind {
            ItemKind::Actor => Owner::Actor(name),
            ItemKind::Scene => Owner::Scene(name),
            _ => return,
        };
        self.guarded.clear();
        self.spawned.clear();
        self.reset_scopes();
        self.handler(h);
        self.pop();
    }

    pub fn handler(&mut self, h: Handler<'a>) {
        self.push();
        let guards = self.guarded.len();
        if let Some(t) = h.trigger() {
            let words = t.words();
            self.hit_kind(&words);
            // `on hit K as p` binds p to the K hit.
            if let Some(i) = words.iter().position(|w| w.text == "as")
                && let (Some(kind), Some(binder)) = (words.get(i - 1), words.get(i + 1))
            {
                let ty = match self.syms.def(kind.text) {
                    Some(Def::Kind) => Ty::Kind(kind.text.to_owned()),
                    Some(Def::Protocol) => Ty::Protocol(kind.text.to_owned()),
                    _ => Ty::Unknown,
                };
                self.bind(
                    *binder,
                    &format!("as {}", binder.text),
                    Local {
                        ty,
                        kind: LocalKind::Let,
                        literal: None,
                    },
                );
            } else if words.first().is_some_and(|w| w.text == "on")
                && t.0.has_token(ldh_syntax::TokenKind::LParen)
            {
                // An event's parameters, typed by its emits (events.rs).
                self.unnamed_event(&words);
                self.extra_binders(&words);
                let event = words.get(1).map_or("", |w| w.text);
                for (i, w) in words.iter().skip(2).enumerate() {
                    let ty = self.event_binder_type(event, i);
                    self.bind(
                        *w,
                        w.text,
                        Local {
                            ty,
                            kind: LocalKind::Binder,
                            literal: None,
                        },
                    );
                }
            }
            if let Some(c) = t.condition() {
                // `when K.alive { … }` runs its body when the condition holds.
                if words.first().is_some_and(|w| w.text == "when") {
                    self.condition(c);
                    self.collect_guards(c);
                } else {
                    self.expr(c);
                }
            }
        }
        if let Some(g) = h.guard() {
            self.condition(g);
            self.collect_guards(g);
        }
        if let Some(b) = h.body() {
            self.block(b);
        }
        self.guarded.truncate(guards);
        self.pop();
    }
}
