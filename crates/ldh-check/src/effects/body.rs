//! The bodies the effect pass reads: each callable, each actor's and
//! scene's script, and each handler.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Handler, Item, ItemKind, Node, Stmt};

use crate::program::NodeKey;

/// What kind of body, which decides the rules that apply to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyKind {
    Fn,
    Proc,
    Task,
    /// An actor's or scene's script.
    Script,
    Handler,
    /// A field's or parameter's default, run by each construction or call
    /// that leaves it out (starts.rs): an expression, in `conds`.
    Default,
    /// A test's statements (callables.rs ▸ check_tests): never in the
    /// pass's `bodies`, so no rule but the ones that judge a test's calls
    /// reads it.
    Test,
}

impl BodyKind {
    /// A body that may wait: loop-must-wait applies, and a reference held
    /// across a wait is checked (04 ▸ 4. Waiting).
    pub fn may_wait(self) -> bool {
        matches!(self, BodyKind::Task | BodyKind::Script | BodyKind::Handler)
    }
}

pub(crate) struct Body<'a> {
    pub file: usize,
    pub parse: &'a Parse,
    pub key: NodeKey,
    pub kind: BodyKind,
    /// The enclosing item's label (`task add_coin`, `actor Coin, handler
    /// on press a`), for diagnostics.
    pub label: String,
    /// The callable's name, or the owner's.
    pub name: &'a str,
    /// The actor that owns the body (a script or handler of an actor).
    pub actor: Option<&'a str>,
    /// The scene that owns the body.
    pub scene: Option<&'a str>,
    /// An `every N` handler, whose trail counts ticks.
    pub timed_trigger: bool,
    /// An `on hit K as b` handler's binder and the kind or protocol `K`.
    pub hit: Option<(&'a str, &'a str)>,
    /// An event handler's parameters, `a` and `b` in `on ping(a, b)`.
    pub event_params: Vec<&'a str>,
    /// The event an `on Event` handler is entered by: not `press`,
    /// `release` or `hit`, which name input and collisions.
    pub event: Option<&'a str>,
    pub stmts: Vec<Stmt<'a>>,
    /// A handler's conditions, evaluated by the runtime each tick before
    /// its body may run: a `when` trigger's and the guard after `when`.
    pub conds: Vec<Node<'a>>,
    /// The item's first token (`task`, `fn`), where a callable's kind is
    /// written.
    pub head: (usize, usize),
    /// A callable that declares a result (`-> u8`).
    pub returns: bool,
    /// A callable's parameter names, in order, for a call that shows them.
    pub params: Vec<&'a str>,
}

impl Body<'_> {
    pub fn diagnostic(
        &self,
        code: Code,
        start: usize,
        end: usize,
        args: &[(&str, &str)],
    ) -> Diagnostic {
        Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes")
            .with_item(self.label.clone())
    }

    pub fn at(&self, code: Code, node: Node<'_>, args: &[(&str, &str)]) -> Diagnostic {
        let (start, end) = node.range();
        self.diagnostic(code, start, end, args)
    }

    /// As [`Body::at`], with the code's second wording, 08's "also".
    pub fn at_also(&self, code: Code, node: Node<'_>, args: &[(&str, &str)]) -> Diagnostic {
        let (start, end) = node.range();
        Diagnostic::from_catalog_also(code, self.parse.span(start, end), args)
            .expect("08's second template, filled with its holes")
            .with_item(self.label.clone())
    }

    /// As [`Body::at`], with 08's further wording `n` (0 is the second).
    pub fn at_alternative(
        &self,
        code: Code,
        n: usize,
        node: Node<'_>,
        args: &[(&str, &str)],
    ) -> Diagnostic {
        let (start, end) = node.range();
        Diagnostic::from_catalog_alternative(code, n, self.parse.span(start, end), args)
            .expect("08's further template, filled with its holes")
            .with_item(self.label.clone())
    }

    /// The 1-based line of byte `offset` in the body's file.
    pub fn line(&self, offset: usize) -> u32 {
        self.parse.span(offset, offset).line
    }
}

/// Every test of every file as a body, in file and source order: read by
/// the rules on where a proc may be called and on what `await` names
/// (callables.rs ▸ check_tests), which 03 ▸ Where a proc may be called
/// holds a test to as a body (review rv242 F1 and F3).
pub(crate) fn tests(files: &[Parse]) -> Vec<Body<'_>> {
    let mut out = Vec::new();
    for (file, parse) in files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Test) {
            let node = Node::new(item.syntax(), item.source_text());
            let name = item.name().map_or("", |n| n.text);
            out.push(Body {
                file,
                parse,
                key: NodeKey::of(file, node),
                kind: BodyKind::Test,
                label: format!("test {name}"),
                name,
                actor: None,
                scene: None,
                timed_trigger: false,
                hit: None,
                event_params: Vec::new(),
                event: None,
                stmts: item.script(),
                conds: Vec::new(),
                head: node.tokens().next().map_or((0, 0), |t| (t.start, t.end())),
                returns: false,
                params: Vec::new(),
            });
        }
    }
    out
}

/// Every body of every file, in file and source order.
pub(crate) fn bodies(files: &[Parse]) -> Vec<Body<'_>> {
    let mut out = Vec::new();
    for (file, parse) in files.iter().enumerate() {
        for item in parse.file().items() {
            collect(file, parse, &item, &mut out);
        }
    }
    out
}

fn collect<'a>(file: usize, parse: &'a Parse, item: &Item<'a>, out: &mut Vec<Body<'a>>) {
    let node = Node::new(item.syntax(), item.source_text());
    let name = item.name().map_or("", |n| n.text);
    let head = node.tokens().next().map_or((0, 0), |t| (t.start, t.end()));
    let base = |kind, label: String| Body {
        file,
        parse,
        key: NodeKey::of(file, node),
        kind,
        label,
        name,
        actor: None,
        scene: None,
        timed_trigger: false,
        hit: None,
        event_params: Vec::new(),
        event: None,
        stmts: Vec::new(),
        conds: Vec::new(),
        head,
        returns: false,
        params: Vec::new(),
    };
    match item.kind {
        ItemKind::Fn | ItemKind::Proc | ItemKind::Task => {
            let (kind, word) = match item.kind {
                ItemKind::Fn => (BodyKind::Fn, "fn"),
                ItemKind::Proc => (BodyKind::Proc, "proc"),
                _ => (BodyKind::Task, "task"),
            };
            let c = item.callable().expect("a callable");
            let stmts = c.body().map(|b| b.stmts().collect()).unwrap_or_default();
            out.push(Body {
                stmts,
                returns: c.ret().is_some(),
                params: c
                    .params()
                    .filter_map(|p| p.name().map(|n| n.text))
                    .collect(),
                ..base(kind, format!("{word} {name}"))
            });
        }
        ItemKind::Actor | ItemKind::Scene => {
            let actor = item.kind == ItemKind::Actor;
            let label = format!("{} {name}", if actor { "actor" } else { "scene" });
            let (a, s) = if actor {
                (Some(name), None)
            } else {
                (None, Some(name))
            };
            // A handler stands only in an owner's body: the grammar takes
            // none in a block, so none in a race or par branch (open
            // question 29).
            for h in item.handlers() {
                let b = Body {
                    actor: a,
                    scene: s,
                    ..base(BodyKind::Handler, String::new())
                };
                out.push(handler(h, &label, b));
            }
            out.push(Body {
                actor: a,
                scene: s,
                stmts: item.script(),
                ..base(BodyKind::Script, label)
            });
        }
        _ => {}
    }
}

/// Handler `h`'s body, filled in from `base` (its owner's fields).
fn handler<'a>(h: Handler<'a>, owner: &str, base: Body<'a>) -> Body<'a> {
    let words = h.trigger().map(|t| t.words()).unwrap_or_default();
    // `every 4` has the one word `every` (the count is a number); `every
    // frame` names no count and has no timer.
    let timed = words.first().is_some_and(|w| w.text == "every")
        && words.get(1).is_none_or(|w| w.text != "frame");
    let hit = words.iter().position(|w| w.text == "as").and_then(|i| {
        let kind = words.get(i.checked_sub(1)?)?;
        Some((words.get(i + 1)?.text, kind.text))
    });
    // As the checker binds them (items.rs ▸ handler): `on ping(a, b)`.
    let event_params = match (hit, h.trigger()) {
        (None, Some(t))
            if words.first().is_some_and(|w| w.text == "on")
                && t.0.has_token(ldh_syntax::TokenKind::LParen) =>
        {
            words.iter().skip(2).map(|w| w.text).collect()
        }
        _ => Vec::new(),
    };
    Body {
        key: NodeKey::of(base.file, h.0),
        timed_trigger: timed,
        hit,
        event_params,
        event: match words.first().map(|w| w.text) {
            Some("on") => words
                .get(1)
                .map(|w| w.text)
                .filter(|w| !matches!(*w, "press" | "release" | "hit")),
            _ => None,
        },
        stmts: h.body().map(|b| b.stmts().collect()).unwrap_or_default(),
        conds: h
            .trigger()
            .and_then(|t| t.condition())
            .into_iter()
            .chain(h.guard())
            .map(|e| e.syntax())
            .collect(),
        label: format!(
            "{owner}, handler {}",
            h.trigger().map_or("", |t| t.0.text())
        ),
        ..base
    }
}
