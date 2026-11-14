//! D-TILE-AT-TILESETS (03 ▸ Asset handles; rulings ▸ Twelfth round 4 and
//! 8, Forty-third round 3, Sixty-seventh round 9): in a program of several
//! tilesets, `tile_at(m, …)` and `settile(m, …)` need a handle whose type
//! names its tileset, `cave.Map`; a bare `map`, which may hold a map of any
//! tileset, is refused, with the fix "write `T.Map`". `props_at` needs no
//! tileset (08's remedy).
//!
//! The handle's type is the walk's (map_types.rs), read once after it: no
//! caller, `return` or array is followed, since a map of another tileset
//! reaching a `T.Map` is D-TYPE-MISMATCH where it is passed. In a program
//! of one tileset bare `map` is that tileset's handle, so nothing is
//! refused.
//!
//! One diagnostic per cause and callable (rulings ▸ Forty-seventh round
//! 5): an indexed handle's cause is its array (`LEVELS[i]`, `LEVELS[j]`
//! and `LEVELS[i + 1]` are one), a call's is its `fn`, and any other
//! handle's is its text.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Expr, Item, Node, Place};

use crate::map_types::ANY_MAP;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// Where an expression stands: its file and item.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    file: usize,
    item: Item<'a>,
}

/// A use to judge: the call's name, its handle argument and where it is.
struct Use<'a> {
    call: &'static str,
    handle: Expr<'a>,
    ctx: Ctx<'a>,
}

/// The callee name and arguments of a call node, when the callee is a
/// bare name: `f(x)` as an expression or a statement, `await f(x)`.
pub(crate) fn call_parts(n: Node<'_>) -> Option<(Node<'_>, Vec<Arg<'_>>)> {
    let callee = match n.kind() {
        NodeKind::CallExpr => n
            .children()
            .next()
            .filter(|c| c.kind() == NodeKind::NameRef)?,
        NodeKind::CallStmt | NodeKind::WaitExpr => {
            let place = n.child(NodeKind::Place)?;
            if !Place(place).segments().is_empty() || n.child(NodeKind::Args).is_none() {
                return None;
            }
            place
        }
        _ => return None,
    };
    let args = n
        .child(NodeKind::Args)
        .into_iter()
        .flat_map(|a| a.children().filter_map(Arg::cast))
        .collect();
    Some((callee, args))
}

/// The `tile_at` and `settile` calls whose handle the walk typed a bare
/// `map` of any tileset.
fn uses<'a>(program: &CheckedProgram<'a>) -> Vec<Use<'a>> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let node = Node::new(item.syntax(), item.source_text());
            for d in node.node.descendants() {
                let Some((callee, args)) = call_parts(Node::new(d, node.source)) else {
                    continue;
                };
                let call = match callee.text().trim() {
                    "tile_at" => "tile_at",
                    "settile" => "settile",
                    _ => continue,
                };
                if matches!(
                    program.resolutions.get(&NodeKey::of(file, callee)),
                    Some(Resolution::Local | Resolution::Param | Resolution::OwnerField)
                ) {
                    continue;
                }
                let handle = args
                    .iter()
                    .find(|a| a.label().is_some_and(|l| l.text == "m"))
                    .or_else(|| args.first().filter(|a| a.label().is_none()))
                    .and_then(|a| a.value());
                let Some(handle) = handle else {
                    continue;
                };
                if program
                    .expr_types
                    .get(&NodeKey::of(file, handle.syntax()))
                    .is_some_and(|t| *t == ANY_MAP)
                {
                    out.push(Use {
                        call,
                        handle,
                        ctx: Ctx { file, item },
                    });
                }
            }
        }
    }
    out
}

/// The item label diagnostics carry: `proc probe`, or `actor Hero,
/// handler every frame` inside a handler.
pub(crate) fn label(item: &Item<'_>, at: usize) -> String {
    Labels::of(item).at(at)
}

/// An item's [`label`]s, found once: a pass that labels many reports in
/// one item reads them here rather than scanning the item's handlers per
/// report (review rv86a F3).
pub(crate) struct Labels {
    base: String,
    handlers: Vec<(usize, usize, String)>,
}

impl Labels {
    pub(crate) fn of(item: &Item<'_>) -> Self {
        let words = item.item_words();
        let base = format!(
            "{} {}",
            words.first().map_or("", |w| w.text),
            item.name().map_or("", |n| n.text)
        );
        let handlers = item
            .handlers()
            .into_iter()
            .map(|h| {
                let (start, end) = h.0.range();
                let trigger = h.trigger().map_or("", |t| t.0.text());
                (start, end, format!("{base}, handler {trigger}"))
            })
            .collect();
        Labels { base, handlers }
    }

    /// The label of a report at byte `at`.
    pub(crate) fn at(&self, at: usize) -> String {
        self.handlers
            .iter()
            .find(|(start, end, _)| (*start..*end).contains(&at))
            .map_or_else(|| self.base.clone(), |(.., l)| l.clone())
    }
}

/// The one cause a handle's type comes from, which one change cures
/// (rulings ▸ Forty-seventh round 5): an indexed handle's array
/// (`LEVELS[i]` and `LEVELS[j]` are one), a call's `fn`, or else the
/// handle as written.
fn cause(program: &CheckedProgram<'_>, file: usize, e: Expr<'_>) -> String {
    let resolved = |n: Node<'_>| program.resolutions.get(&NodeKey::of(file, n));
    match e {
        Expr::Paren(p) if p.inner().is_some() => {
            return cause(program, file, p.inner().expect("checked"));
        }
        Expr::Index(i) => {
            if let Some(Expr::Name(n)) = i.base()
                && let Some(Resolution::Item(Def::Const | Def::Var)) = resolved(n.0)
                && let Some(w) = n.name()
            {
                return format!("{}[]", w.text);
            }
        }
        Expr::Call(c) => {
            if let Some(Expr::Name(n)) = c.callee()
                && let Some(Resolution::Item(Def::Fn)) = resolved(n.0)
                && let Some(w) = n.name()
            {
                return format!("{}()", w.text);
            }
        }
        _ => {}
    }
    e.syntax().text().trim().to_owned()
}

/// D-TILE-AT-TILESETS once per handle and callable, at the first `tile_at`
/// or `settile` (counting the others) given a bare `map` in a program of
/// several tilesets.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    if !program.symbols.several_tilesets() {
        return Vec::new();
    }
    let uses = uses(program);
    if uses.is_empty() {
        return Vec::new();
    }
    let sets = &program.symbols.tilesets;
    // Once per handle and callable, at its first use in source order, the
    // others counted (rulings ▸ Forty-seventh round 5): one change, the
    // handle's type, cures them all.
    let mut causes: Vec<(Use<'_>, usize)> = Vec::new();
    let mut index: HashMap<(usize, usize, String), usize> = HashMap::new();
    for u in uses {
        let (item_at, _) = Node::new(u.ctx.item.syntax(), u.ctx.item.source_text()).range();
        let key = (u.ctx.file, item_at, cause(program, u.ctx.file, u.handle));
        match index.get(&key) {
            Some(&i) => causes[i].1 += 1,
            None => {
                index.insert(key, causes.len());
                causes.push((u, 0));
            }
        }
    }
    causes
        .into_iter()
        .map(|(u, more)| diagnostic(program, &u, sets, more))
        .collect()
}

/// D-TILE-AT-TILESETS at use `u`, in a program of tilesets `sets`,
/// counting `more` other uses of the handle in its callable.
fn diagnostic(program: &CheckedProgram<'_>, u: &Use<'_>, sets: &[&str], more: usize) -> Diagnostic {
    let parse = &program.files[u.ctx.file];
    let (start, end) = u.handle.syntax().range();
    let text = u.handle.syntax().text().trim();
    let listed = sets.join(", ");
    let example = sets.first().copied().unwrap_or("T");
    let args = [
        ("call", u.call),
        ("map", text),
        ("tilesets", listed.as_str()),
        ("tileset", example),
    ];
    let span = parse.span(start, end);
    let d = if more == 0 {
        Diagnostic::from_catalog(Code::TileAtTilesets, span, &args)
    } else {
        let more = crate::scene_current::more_places(more);
        let item = format!(
            "{} {}",
            u.ctx.item.item_words().first().map_or("", |w| w.text),
            u.ctx.item.name().map_or("", |n| n.text)
        );
        let mut all = args.to_vec();
        all.extend([("more", more.as_str()), ("item", item.as_str())]);
        Diagnostic::from_catalog_also(Code::TileAtTilesets, span, &all)
    };
    d.expect("08's template, filled with its holes")
        .with_item(label(&u.ctx.item, start))
}
