//! Declarations: each item's scope, label and owner, as items.rs opens
//! them. A callable's defaults are resolved before its parameters are
//! bound (03:75); an owner's handlers each have a scope of their own,
//! walked before its script, whose locals they never see.

use crate::symbols::Def;

use super::super::scope::{OwnerCtx, trigger_binders};
use super::super::stmt::{Handler, Item, ItemBody, Param};
use super::super::tree::Ident;
use super::{LocalKind, Resolver};

impl<'a> Resolver<'a, '_> {
    pub fn item(&mut self, item: &Item<'a>) {
        let name = item.name.map_or("", |n| n.text);
        self.scopes.clear();
        self.scopes.push();
        self.temps.clear();
        self.temp_roots.clear();
        self.next_slot = 0;
        self.item_start = item.origin.span.start;
        self.owner = OwnerCtx::None;
        self.label.clear();
        match &item.body {
            ItemBody::Callable { params, body, .. } => {
                let word = match self.syms.def(name) {
                    Some(Def::Fn) => "fn",
                    Some(Def::Task) => "task",
                    _ => "proc",
                };
                self.label = format!("{word} {name}");
                self.defaults(params);
                for (i, p) in params.iter().enumerate() {
                    if let Some(n) = p.name {
                        let decl = format!("parameter {}", n.text);
                        let pool = p.ty.is_some_and(|t| {
                            matches!(t.shape(), ldh_syntax::ast::TypeShape::Pool { .. })
                        });
                        let kind = LocalKind::Param {
                            index: i as u32,
                            inout: p.inout,
                            pool,
                        };
                        self.bind(n, &decl, kind);
                    }
                }
                self.opt_block(body.as_ref());
            }
            ItemBody::Binding { init, .. } => {
                let word = if item.kind == ldh_syntax::ast::ItemKind::Var {
                    "var"
                } else {
                    "let"
                };
                self.label = format!("{word} {name}");
                self.opt_expr(init.as_ref());
            }
            ItemBody::Owner {
                fields,
                settings,
                handlers,
                script,
            } => {
                let (word, owner) = if item.kind == ldh_syntax::ast::ItemKind::Actor {
                    ("actor", OwnerCtx::Actor(name))
                } else {
                    ("scene", OwnerCtx::Scene(name))
                };
                self.owner = owner;
                self.label = format!("{word} {name}");
                self.defaults(fields);
                for s in settings {
                    self.opt_expr(s.map.as_ref());
                }
                let base = self.label.clone();
                // Each handler and the script is a body of its own, with
                // its own locals (the typed AST's `Body`), numbered from 0.
                for h in handlers {
                    let trigger = h.trigger.map_or("", |t| t.text());
                    self.label = format!("{base}, handler {trigger}");
                    self.next_slot = 0;
                    self.handler(h);
                    let key = (self.file, h.origin.span.start);
                    self.out.item_slots.insert(key, self.next_slot);
                }
                self.label = base;
                self.next_slot = 0;
                self.stmts(&script.stmts);
            }
            ItemBody::Test { scene, script } => {
                if let Some(s) = scene {
                    self.owner = OwnerCtx::Scene(s.text);
                }
                self.label = format!("test {name}");
                self.stmts(&script.stmts);
            }
            ItemBody::Record { fields } => {
                self.label = format!("record {name}");
                self.defaults(fields);
            }
            ItemBody::Union { variants } => {
                self.label = format!("union {name}");
                for (_, fields) in variants {
                    self.defaults(fields);
                }
            }
            ItemBody::Table { rows, .. } => {
                self.label = format!("table {name}");
                for r in rows {
                    for c in &r.cells {
                        self.opt_expr(Some(c));
                    }
                }
            }
            ItemBody::Raster { bands, .. } => {
                self.label = format!("raster {name}");
                for b in bands {
                    self.opt_expr(Some(&b.value));
                }
            }
            ItemBody::Game { edition } => {
                self.label = format!("game {name}");
                self.opt_expr(edition.as_ref());
            }
            ItemBody::Map { spawns, .. } => {
                self.label = format!("map {name}");
                for (_, s) in spawns {
                    self.spawn(s);
                }
            }
            ItemBody::Other | ItemBody::Event { .. } => {}
        }
    }

    fn defaults(&mut self, params: &[Param<'a>]) {
        for p in params {
            self.opt_expr(p.default.as_ref());
        }
    }

    /// A handler: its trigger's binders, condition and guard, and body, in
    /// a scope of its own (items.rs ▸ handler).
    fn handler(&mut self, h: &Handler<'a>) {
        self.scopes.push();
        if let Some(t) = h.trigger {
            let as_binder = t.words().any(|w| w.text == "as");
            for w in trigger_binders(t) {
                let id = Ident::of(w);
                if as_binder {
                    let decl = format!("as {}", w.text);
                    self.bind(id, &decl, LocalKind::Let);
                } else {
                    self.bind(id, w.text, LocalKind::Binder);
                }
            }
        }
        self.opt_expr(h.condition.as_ref());
        self.opt_expr(h.guard.as_ref());
        self.opt_block(h.body.as_ref());
        self.scopes.pop();
    }
}
