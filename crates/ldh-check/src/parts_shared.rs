//! W-PARTS-SHARED (04 §7 ▸ Sprite parts): the look belongs to the sprite,
//! so two actors showing one parted sprite show one look, and a scene that
//! can hold two is warned.
//!
//! "Can hold" means capacity (rulings ▸ Thirty-eighth round 2, question
//! 106): the kinds the scene's own body spawns (its script and handlers),
//! the kinds its map's legend spawns, and, transitively, the kinds those
//! actors' bodies spawn and the kinds spawned by the program's procs and
//! tasks that any of them calls. A kind counts twice when its pool holds
//! two or more (a literal size or a top-level `let` of one), however many
//! `spawn` statements name it; a single kind has one slot (03 ▸ Single
//! kinds). A map chosen from a set (`map LEVELS[i]`) and a pool sized by
//! anything else are not followed, so the warning can be missed there.

use std::collections::{BTreeSet, HashMap};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::symbols::Symbols;

/// What the whole program declares that the rule reads.
#[derive(Default)]
struct Facts<'a> {
    /// Each actor kind's sprite and the kinds its body spawns.
    actors: HashMap<&'a str, (Option<&'a str>, Vec<&'a str>)>,
    /// The kinds each map's legend spawns.
    maps: HashMap<&'a str, Vec<&'a str>>,
    /// Each pool's size, where it is a literal or a `let` of one.
    pool_sizes: HashMap<&'a str, u64>,
    /// Each top-level `let` whose value is an integer literal.
    consts: HashMap<&'a str, u64>,
    /// Each proc's and task's spawns.
    callables: HashMap<&'a str, Vec<&'a str>>,
    /// The names each item's body calls, by the item's name.
    calls: HashMap<&'a str, Vec<&'a str>>,
}

/// The callee head of each call under `n`: `fill` in `fill()` and in
/// `await fill()`, `m` in `m.f()`. Only a name that is a proc or task is
/// followed, so a head that is anything else does no harm.
fn called<'a>(n: Node<'a>) -> Vec<&'a str> {
    let calls = [
        NodeKind::CallStmt,
        NodeKind::CallExpr,
        NodeKind::AwaitStmt,
        NodeKind::AwaitExpr,
    ];
    n.node
        .descendants()
        .into_iter()
        .filter(|d| calls.contains(&d.kind))
        .filter_map(|d| {
            d.descendants()
                .into_iter()
                .flat_map(|x| x.significant_tokens().collect::<Vec<_>>())
                .filter(|t| t.text(n.source) != "await")
                .min_by_key(|t| t.start)
                .filter(|t| t.kind == ldh_syntax::TokenKind::Ident)
                .map(|t| t.text(n.source))
        })
        .collect()
}

/// The kinds the `spawn` nodes and legend entries under `n` name.
fn spawned<'a>(n: Node<'a>) -> Vec<&'a str> {
    n.node
        .descendants()
        .into_iter()
        .filter(|d| {
            matches!(
                d.kind,
                NodeKind::SpawnStmt | NodeKind::SpawnExpr | NodeKind::LegendEntry
            )
        })
        .filter_map(|d| {
            let words: Vec<_> = Node::new(d, n.source).words().collect();
            let at = words.iter().position(|w| w.text == "spawn")?;
            words.get(at + 1).map(|w| w.text)
        })
        .collect()
}

fn item_node<'a>(item: &Item<'a>) -> Node<'a> {
    Node::new(item.syntax(), item.source_text())
}

/// The word after `word` among `item`'s own words.
fn after<'a>(item: &Item<'a>, word: &str) -> Option<&'a str> {
    let words = item.item_words();
    let at = words.iter().position(|w| w.text == word)?;
    words.get(at + 1).map(|w| w.text)
}

fn integer(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

impl<'a> Facts<'a> {
    fn collect(files: &'a [Parse]) -> Self {
        let mut f = Facts::default();
        let mut pools: Vec<(&'a str, &'a str)> = Vec::new();
        for item in files
            .iter()
            .flat_map(|p| p.file().items().collect::<Vec<_>>())
        {
            let Some(name) = item.name().map(|n| n.text) else {
                continue;
            };
            f.calls.insert(name, called(item_node(&item)));
            match item.kind {
                ItemKind::Proc | ItemKind::Task => {
                    f.callables.insert(name, spawned(item_node(&item)));
                }
                ItemKind::Actor => {
                    let sprite = after(&item, "sprite");
                    f.actors.insert(name, (sprite, spawned(item_node(&item))));
                }
                ItemKind::Map => {
                    f.maps.insert(name, spawned(item_node(&item)));
                }
                ItemKind::Pool => {
                    // `pool band: A[4]`: the word or number inside the brackets.
                    let size = item
                        .syntax()
                        .significant_tokens()
                        .skip_while(|t| t.kind != ldh_syntax::TokenKind::LBrack)
                        .nth(1)
                        .map(|t| t.text(item.source_text()));
                    if let Some(size) = size {
                        pools.push((name, size));
                    }
                }
                ItemKind::Const => {
                    let value = item
                        .binding()
                        .and_then(|b| b.init())
                        .and_then(|e| integer(e.syntax().text()));
                    if let Some(v) = value {
                        f.consts.insert(name, v);
                    }
                }
                _ => {}
            }
        }
        for (pool, size) in pools {
            let n = integer(size).or_else(|| f.consts.get(size).copied());
            if let Some(n) = n {
                f.pool_sizes.insert(pool, n);
            }
        }
        f
    }

    /// The kinds scene `scene` can hold: its own spawns, its map's
    /// legend's, and what those actors and the callables any of them
    /// calls spawn, transitively.
    fn held(&self, scene: &Item<'a>) -> BTreeSet<&'a str> {
        let node = item_node(scene);
        let mut todo = spawned(node);
        let map = node
            .node
            .descendants()
            .into_iter()
            .find(|d| d.kind == NodeKind::MapDecl)
            .and_then(|d| Node::new(d, node.source).words().nth(1))
            .map(|w| w.text);
        if let Some(legend) = map.and_then(|m| self.maps.get(m)) {
            todo.extend(legend.iter().copied());
        }
        let mut held = BTreeSet::new();
        let mut callers = vec![scene.name().map_or("", |n| n.text)];
        let mut visited = BTreeSet::new();
        loop {
            // Each caller's callees, and theirs, add their spawns.
            while let Some(caller) = callers.pop() {
                for callee in self.calls.get(caller).into_iter().flatten() {
                    if let Some(spawns) = self.callables.get(callee)
                        && visited.insert(*callee)
                    {
                        todo.extend(spawns.iter().copied());
                        callers.push(callee);
                    }
                }
            }
            let Some(kind) = todo.pop() else { break };
            if held.insert(kind) {
                if let Some((_, more)) = self.actors.get(kind) {
                    todo.extend(more.iter().copied());
                }
                callers.push(kind);
            }
        }
        held
    }
}

/// W-PARTS-SHARED for every scene of the program.
pub(crate) fn check(files: &[Parse], syms: &Symbols<'_>) -> Vec<Diagnostic> {
    if syms.sprite_parts.is_empty() {
        return Vec::new();
    }
    let facts = Facts::collect(files);
    let mut out = Vec::new();
    for parse in files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let Some(name) = scene.name() else { continue };
            let mut counts: HashMap<&str, u64> = HashMap::new();
            for kind in facts.held(&scene) {
                let Some((Some(sprite), _)) = facts.actors.get(kind) else {
                    continue;
                };
                if !syms.sprite_parts.contains_key(sprite) {
                    continue;
                }
                let slots = syms
                    .kinds
                    .get(kind)
                    .and_then(|k| k.pool)
                    .and_then(|p| facts.pool_sizes.get(p))
                    .map_or(1, |&n| n.min(2));
                *counts.entry(sprite).or_default() += slots;
            }
            let mut shared: Vec<&str> = counts
                .into_iter()
                .filter(|(_, n)| *n >= 2)
                .map(|(s, _)| s)
                .collect();
            shared.sort_unstable();
            for sprite in shared {
                let span = parse.span(name.token.start, name.token.end());
                let d = Diagnostic::from_catalog(
                    Code::PartsShared,
                    span,
                    &[("scene", name.text), ("sprite", sprite)],
                )
                .expect("08's template, filled with its holes")
                .with_item(format!("scene {}", name.text));
                out.push(d);
            }
        }
    }
    out
}
