//! Declarations, each in its own shape, and the index of the untyped
//! top-level `let`s whose uses become their value.

use std::collections::HashMap;

use ldh_syntax::Parse;
use ldh_syntax::ast::{
    Expr as SExpr, Item as CstItem, ItemKind, LitKind, Node, Param as SParam, UnOp,
};

use super::{Constant, Desugarer, OwnerCtx};
use crate::core_lang::stmt::{Handler, Item, ItemBody, Param};
use crate::core_lang::tree::Ident;
use crate::symbols::Def;

/// The numeric literal an untyped top-level `let`'s value is, inside any
/// parentheses, negated or not; None for any other value. A `true`, a
/// string or a char is no constant today's checker types (const_values.rs
/// ▸ const_type gives it Unknown), so it stays a name (review rv43).
fn literal_value(e: SExpr<'_>) -> Option<Constant<'_>> {
    match e {
        SExpr::Paren(p) => literal_value(p.inner()?),
        SExpr::Literal(l) if matches!(l.kind(), LitKind::Int | LitKind::Fixed) => {
            Some(Constant::Literal {
                value: l,
                negated: false,
            })
        }
        SExpr::Unary(u) if u.op() == Some(UnOp::Neg) => match u.operand()? {
            SExpr::Literal(l) if matches!(l.kind(), LitKind::Int | LitKind::Fixed) => {
                Some(Constant::Literal {
                    value: l,
                    negated: true,
                })
            }
            _ => None,
        },
        _ => None,
    }
}

/// Each untyped top-level `let` whose uses become its value, by name: one
/// that today's constant folding (const_values.rs) folds exactly from
/// integer literals and other such `let`s (rulings ▸ Fifty-sixth round 2,
/// 04:82); one whose value is one fixed-point literal, kept as written;
/// else one that folds exactly with a fixed-point literal in it
/// (fixed_fold.rs). The first declaration of a name wins (a second is
/// D-MEMBER-TWICE).
pub(super) fn constants(files: &[Parse]) -> HashMap<&str, Constant<'_>> {
    use crate::core_lang::tree::Folded;
    let folded = crate::const_values::index(files);
    let fixed = super::fixed_fold::fixed_constants(files, &folded);
    let mut out = HashMap::new();
    for f in files {
        for item in f.file().items().filter(|i| i.kind == ItemKind::Const) {
            let Some(b) = item.binding() else { continue };
            if b.ty().is_some() {
                continue;
            }
            let Some(name) = b.name() else { continue };
            let one_literal = || {
                b.init()
                    .and_then(literal_value)
                    .filter(|_| folded.fixed_literal(name.text))
            };
            let c = match folded.literal(name.text) {
                Some(v) => Some(Constant::Folded(Folded::Int(v))),
                None => one_literal().or_else(|| {
                    fixed
                        .get(name.text)
                        .map(|r| Constant::Folded(Folded::Fixed(*r)))
                }),
            };
            if let Some(c) = c {
                out.entry(name.text).or_insert(c);
            }
        }
    }
    out
}

impl<'a> Desugarer<'a, '_> {
    pub fn item(&mut self, item: &CstItem<'a>) -> Item<'a> {
        let n = Node::new(item.syntax(), item.source_text());
        let name = item.name();
        let text = name.map_or("", |n| n.text);
        self.scopes.clear();
        self.scopes.push();
        self.next_temp = 0;
        self.owner = OwnerCtx::None;
        self.label = String::new();
        let body = match item.kind {
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task => self.callable(item, text),
            ItemKind::Var | ItemKind::Const => {
                let word = if item.kind == ItemKind::Var {
                    "var"
                } else {
                    "let"
                };
                self.label = format!("{word} {text}");
                let b = item.binding().expect("a binding");
                ItemBody::Binding {
                    ty: b.ty(),
                    init: b.init().map(|e| self.expr(e)),
                }
            }
            ItemKind::Actor | ItemKind::Scene => self.owner(item, text),
            ItemKind::Test => {
                let words = item.item_words();
                let scene = words
                    .iter()
                    .position(|w| w.text == "in")
                    .and_then(|i| words.get(i + 1));
                if let Some(s) = scene {
                    self.owner = OwnerCtx::Scene(s.text);
                }
                self.label = format!("test {text}");
                let body = n.child(ldh_syntax::NodeKind::TestBlock).unwrap_or(n);
                ItemBody::Test {
                    scene: scene.map(|s| Ident::of(*s)),
                    script: self.script(item.script(), body),
                }
            }
            ItemKind::Record => {
                self.label = format!("record {text}");
                ItemBody::Record {
                    fields: item.record_fields().map(|p| self.param(p)).collect(),
                }
            }
            ItemKind::Event => {
                self.label = format!("event {text}");
                ItemBody::Event {
                    payload: item.event_payload().map(|p| self.param(p)).collect(),
                }
            }
            ItemKind::Union => {
                self.label = format!("union {text}");
                let variants = item
                    .variants()
                    .into_iter()
                    .map(|v| {
                        (
                            v.name().map(Ident::of),
                            v.fields().map(|p| self.param(p)).collect(),
                        )
                    })
                    .collect();
                ItemBody::Union { variants }
            }
            ItemKind::Table => self.table(item, text),
            ItemKind::Raster => self.raster(item, text),
            ItemKind::Game => ItemBody::Game {
                edition: crate::check_sources::field_value(item, "edition")
                    .and_then(ldh_syntax::ast::Expr::cast)
                    .map(|e| self.expr(e)),
            },
            ItemKind::Map => self.map(n, text),
            _ => ItemBody::Other,
        };
        Item {
            kind: item.kind,
            name: name.map(Ident::of),
            body,
            origin: self.at(n),
        }
    }

    /// Map `n`'s text literal, and each legend spawn with arguments as the
    /// spawn statement it acts as (05 ▸ Spawn points in maps), its
    /// arguments bound to the fields they set.
    fn map(&mut self, n: Node<'a>, name: &'a str) -> ItemBody<'a> {
        use ldh_syntax::{NodeKind, TokenKind};
        self.label = format!("map {name}");
        let raw = n
            .tokens()
            .find(|t| t.kind == TokenKind::RawString)
            .map(|t| t.text(n.source));
        let mut spawns = Vec::new();
        for d in n.node.descendants() {
            let e = Node::new(d, n.source);
            if d.kind != NodeKind::LegendEntry || e.child(NodeKind::Args).is_none() {
                continue;
            }
            let Some(ch) = e.tokens().find(|t| t.kind == TokenKind::Char) else {
                continue;
            };
            let words: Vec<_> = e.words().collect();
            let Some(at) = words.iter().position(|w| w.text == "spawn") else {
                continue;
            };
            let kind = words.get(at + 1).copied();
            let pool = match words.get(at + 2) {
                Some(w) if w.text == "in" => words.get(at + 3).copied(),
                _ => None,
            };
            let args = super::args_of(e);
            spawns.push((ch.text(n.source), self.spawn(e, kind, &args, pool)));
        }
        ItemBody::Map { raw, spawns }
    }

    fn callable(&mut self, item: &CstItem<'a>, name: &'a str) -> ItemBody<'a> {
        let c = item.callable().expect("a callable");
        let word = match self.syms.def(name) {
            Some(Def::Fn) => "fn",
            Some(Def::Task) => "task",
            _ => "proc",
        };
        self.label = format!("{word} {name}");
        // A default is elaborated in the declaration's scope (03:75), so
        // each is desugared before any parameter is bound.
        let params: Vec<Param<'a>> = c.params().map(|p| self.param(p)).collect();
        for p in &params {
            if let Some(n) = p.name {
                self.scopes.bind(n.text, ());
            }
        }
        let body = c.body().map(|b| self.block(Some(b), c.0));
        ItemBody::Callable {
            params,
            ret: c.ret(),
            body,
        }
    }

    fn param(&mut self, p: SParam<'a>) -> Param<'a> {
        Param {
            name: p.name().map(Ident::of),
            inout: p.is_inout(),
            ty: p.ty(),
            default: p.default().map(|e| self.expr(e)),
            origin: self.at(p.0),
        }
    }

    fn owner(&mut self, item: &CstItem<'a>, name: &'a str) -> ItemBody<'a> {
        let (word, ctx) = if item.kind == ItemKind::Actor {
            ("actor", OwnerCtx::Actor(name))
        } else {
            ("scene", OwnerCtx::Scene(name))
        };
        self.owner = ctx;
        self.label = format!("{word} {name}");
        let fields = item
            .fields()
            .into_iter()
            .map(|f| Param {
                name: f.name().map(Ident::of),
                inout: false,
                ty: f.ty(),
                default: f.default().map(|e| self.expr(e)),
                origin: self.at(f.0),
            })
            .collect();
        let base = self.label.clone();
        let handlers = item
            .handlers()
            .into_iter()
            .map(|h| {
                let trigger = h.trigger();
                self.label = format!("{base}, handler {}", trigger.map_or("", |t| t.0.text()));
                self.scopes.push();
                if let Some(t) = trigger {
                    // A trigger's binders: `as p`, an event's payload names.
                    for w in crate::core_lang::scope::trigger_binders(t.0) {
                        self.scopes.bind(w.text, ());
                    }
                }
                let condition = trigger.and_then(|t| t.condition()).map(|e| self.expr(e));
                let guard = h.guard().map(|e| self.expr(e));
                let body = h.body().map(|b| self.block(Some(b), h.0));
                self.scopes.pop();
                Handler {
                    trigger: trigger.map(|t| t.0),
                    condition,
                    guard,
                    body,
                    origin: self.at(h.0),
                }
            })
            .collect();
        self.label = base;
        let body_node = Node::new(item.syntax(), item.source_text());
        let body_node = body_node
            .child(ldh_syntax::NodeKind::OwnerBody)
            .unwrap_or(body_node);
        ItemBody::Owner {
            fields,
            settings: self.settings(body_node),
            handlers,
            script: self.script(item.script(), body_node),
        }
    }
}
