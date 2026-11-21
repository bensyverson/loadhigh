//! The typed AST's bodies, each with the item it belongs to, and the
//! expressions outside them, in the program's own files.

use ldh_ir::ast::{Body, CallableId, CallableKind, Expr, Handler, KindId, SceneId, SceneSetting};

use crate::Ctx;
use crate::walk::{Visit, expr};

/// What a body belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Kind(KindId),
    Scene(SceneId),
    Callable(CallableId),
    Test,
}

/// One body the author wrote: an actor's or a scene's script or handler,
/// a callable's body, or a test's.
pub struct Unit<'a> {
    pub owner: Owner,
    /// The owner as a diagnostic's item names it: `actor Hero`.
    pub owner_label: String,
    /// The item: the owner, then the handler when there is one (`actor
    /// Hero, handler on hit Slime`).
    pub label: String,
    pub handler: Option<&'a Handler>,
    pub body: &'a Body,
}

/// Every body in the program's own files, in declaration order: kinds,
/// scenes, callables, then tests.
pub fn units<'a>(cx: &Ctx<'a>) -> Vec<Unit<'a>> {
    let t = cx.typed;
    let mut out = Vec::new();
    let mut owner_units =
        |owner: Owner, label: String, handlers: &'a [Handler], script: &'a Body| {
            for h in handlers {
                out.push(Unit {
                    owner,
                    owner_label: label.clone(),
                    label: format!("{label}, handler {}", handler_head(cx, h)),
                    handler: Some(h),
                    body: &h.body,
                });
            }
            out.push(Unit {
                owner,
                owner_label: label.clone(),
                label,
                handler: None,
                body: script,
            });
        };
    for (i, k) in t.kinds.iter().enumerate() {
        if cx.in_program(k.origin) {
            owner_units(
                Owner::Kind(KindId(i as u32)),
                format!("actor {}", k.name),
                &k.handlers,
                &k.script,
            );
        }
    }
    for (i, s) in t.scenes.iter().enumerate() {
        if cx.in_program(s.origin) {
            owner_units(
                Owner::Scene(SceneId(i as u32)),
                format!("scene {}", s.name),
                &s.handlers,
                &s.script,
            );
        }
    }
    for (i, c) in t.callables.iter().enumerate() {
        if cx.in_program(c.origin) {
            let word = match c.kind {
                CallableKind::Fn => "fn",
                CallableKind::Proc => "proc",
                CallableKind::Task => "task",
            };
            let label = format!("{word} {}", c.name);
            out.push(Unit {
                owner: Owner::Callable(CallableId(i as u32)),
                owner_label: label.clone(),
                label,
                handler: None,
                body: &c.body,
            });
        }
    }
    for test in &t.tests {
        if cx.in_program(test.origin) {
            let label = format!("test {}", test.name);
            out.push(Unit {
                owner: Owner::Test,
                owner_label: label.clone(),
                label,
                handler: None,
                body: &test.body,
            });
        }
    }
    out
}

/// A handler as a message names it: its head without an `on hit`
/// binder, `on hit Shot` for `on hit Shot as s` (08's L-COUNTER-WRAP and
/// L-HANDLER-WAITS examples).
pub fn handler_name(cx: &Ctx<'_>, h: &Handler) -> String {
    let head = handler_head(cx, h);
    let mut words: Vec<&str> = head.split(' ').collect();
    if matches!(words.as_slice(), ["on", "hit", _, "as", _, ..]) {
        words.drain(3..5);
    }
    words.join(" ")
}

/// A handler's head as written, `on hit Slime` or `every frame when !dead`.
pub fn handler_head(cx: &Ctx<'_>, h: &Handler) -> String {
    let text = cx.text(h.origin);
    let head = text.split('{').next().unwrap_or(text);
    head.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every expression outside the bodies: defaults, initializers, table
/// cells, a scene's `map` and a raster's bands, in the program's own files.
pub fn declarations<'a>(cx: &Ctx<'a>, v: &mut impl Visit<'a>) {
    let t = cx.typed;
    let fields = |fs: &'a [ldh_ir::ast::FieldDecl], v: &mut dyn FnMut(&'a Expr)| {
        for f in fs {
            if let Some(d) = &f.default {
                v(d);
            }
        }
    };
    let mut all: Vec<(Option<Owner>, &'a Expr)> = Vec::new();
    let mut push = |e: &'a Expr| all.push((None, e));
    for r in &t.records {
        fields(&r.fields, &mut push);
    }
    for u in &t.unions {
        for var in &u.variants {
            fields(&var.fields, &mut push);
        }
    }
    for p in &t.protocols {
        fields(&p.fields, &mut push);
    }
    for g in &t.globals {
        if let Some(e) = &g.value {
            push(e);
        }
    }
    for table in &t.tables {
        for row in &table.rows {
            for c in &row.cells {
                push(c);
            }
        }
    }
    for c in &t.callables {
        for p in &c.params {
            if let Some(d) = &p.default {
                push(d);
            }
        }
    }
    for r in &t.rasters {
        for b in &r.bands {
            push(&b.value);
        }
    }
    // A field default and a scene's `map` name the owner's own fields.
    for (i, k) in t.kinds.iter().enumerate() {
        for f in &k.fields {
            if let Some(d) = &f.decl.default {
                all.push((Some(Owner::Kind(KindId(i as u32))), d));
            }
        }
    }
    for (i, s) in t.scenes.iter().enumerate() {
        let owner = Some(Owner::Scene(SceneId(i as u32)));
        for f in &s.fields {
            if let Some(d) = &f.default {
                all.push((owner, d));
            }
        }
        for setting in &s.settings {
            if let SceneSetting::Map(e) = setting {
                all.push((owner, e));
            }
        }
    }
    for (owner, e) in all {
        if cx.in_program(e.origin) {
            v.declaring(owner);
            expr(e, v);
        }
    }
}
