//! The bodies the effect pass reads: each callable, each actor's and
//! scene's script, and each handler.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, ItemKind, Node, Stmt};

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
    pub stmts: Vec<Stmt<'a>>,
    /// The item's first token (`task`, `fn`), where a callable's kind is
    /// written.
    pub head: (usize, usize),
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

    /// The 1-based line of byte `offset` in the body's file.
    pub fn line(&self, offset: usize) -> u32 {
        self.parse.span(offset, offset).line
    }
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
        stmts: Vec::new(),
        head,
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
            for h in item.handlers() {
                // `every 4` has the one word `every` (the count is a
                // number); `every frame` names no count and has no timer.
                let words = h.trigger().map(|t| t.words()).unwrap_or_default();
                let timed = words.first().is_some_and(|w| w.text == "every")
                    && words.get(1).is_none_or(|w| w.text != "frame");
                out.push(Body {
                    key: NodeKey::of(file, h.0),
                    actor: a,
                    scene: s,
                    timed_trigger: timed,
                    stmts: h.body().map(|b| b.stmts().collect()).unwrap_or_default(),
                    ..base(
                        BodyKind::Handler,
                        format!(
                            "{label}, handler {}",
                            h.trigger().map_or("", |t| t.0.text())
                        ),
                    )
                });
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
