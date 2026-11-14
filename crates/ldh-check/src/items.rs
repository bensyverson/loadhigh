//! The items: callables, owners (actors and scenes) with their fields and
//! handlers, tests and top-level bindings. The checks of declarations
//! alone are the post-pass's (decl_checks.rs).

use ldh_syntax::ast::{Handler, Item, ItemKind};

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
                self.conformance_names(item, name);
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
                for s in item.script() {
                    self.stmt(s);
                }
            }
            ItemKind::Record => {
                self.owner = Owner::Top;
                self.label = format!("record {name}");
                self.record_defaults(item);
            }
            ItemKind::Union => {
                self.owner = Owner::Top;
                self.label = format!("union {name}");
                self.member_fields(item);
            }
            ItemKind::Protocol => {
                self.owner = Owner::Top;
                self.label = format!("protocol {name}");
                self.member_fields(item);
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
                let ty = b.ty().map(|t| self.resolve_type(t));
                self.top_let = item.kind == ItemKind::Const;
                let v = self.initializer(keyword, b.name(), ty.as_ref(), b.init());
                self.top_let = false;
                if let (Some(init), Some(ty)) = (b.init(), ty) {
                    self.value_into(&ty, &v, init);
                }
            }
            ItemKind::Sprite => {
                self.owner = Owner::Top;
                self.label = format!("sprite {name}");
                self.anim_frames(item, name);
            }
            ItemKind::Raster => {
                self.owner = Owner::Top;
                self.label = format!("raster {name}");
                self.band_values(item);
            }
            _ => {}
        }
        self.pop();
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
        let types = self.param_defaults(c);
        for (p, ty) in c.params().zip(types) {
            let Some(pname) = p.name() else { continue };
            // An `inout` one is D-INOUT-IN-TASK (decl_checks.rs).
            if def == Def::Task && !p.is_inout() {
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

    /// Each protocol an actor conforms to that names no protocol: a use of
    /// the name. D-PROTOCOL-FIELD-MISSING is the post-pass's
    /// (decl_checks.rs).
    fn conformance_names(&mut self, item: &Item<'a>, kind: &str) {
        if !self.syms.kinds.contains_key(kind) {
            return;
        }
        for proto in item.conforms() {
            let named = self.syms.imported_type(proto.text).unwrap_or(proto.text);
            if !self.syms.protocols.contains_key(named) {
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
            if let (Some(n), Some(t)) = (p.name(), p.ty()) {
                self.pool_param_held(n, t);
            }
            if let (Some(d), Some(_)) = (p.default(), p.name()) {
                let v = self.expr_expecting(d, &ty);
                self.value_into(&ty, &v, d);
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
            if let (Some(d), Some(_)) = (f.default(), f.name()) {
                let v = self.expr_expecting(d, &ty);
                self.value_into(&ty, &v, d);
            }
        }
    }

    fn owner_body(&mut self, item: &Item<'a>) {
        for f in item.fields() {
            let ty = f.ty().map_or(Ty::Unknown, |t| self.resolve_type(t));
            if let (Some(t), Some(n)) = (f.ty(), f.name()) {
                let at = (n.token.start, n.token.end());
                self.pool_written(crate::pool_param::FIELD_PLACE, n.text, at, t);
            }
            if let (Some(d), Some(_)) = (f.default(), f.name()) {
                let v = self.expr_expecting(d, &ty);
                self.value_into(&ty, &v, d);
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
