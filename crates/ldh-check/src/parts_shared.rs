//! W-PARTS-SHARED (04 §7 ▸ Sprite parts): the look belongs to the sprite,
//! so two actors showing one parted sprite show one look, and a scene that
//! can hold two is warned.
//!
//! "Can hold" means capacity (rulings ▸ Thirty-eighth round 2, question
//! 106): the kinds the scene's own body spawns (its script and handlers),
//! the kinds its map's legend spawns, and, transitively, the kinds those
//! actors' bodies spawn and the kinds spawned by the program's procs and
//! tasks that any of them calls. Each of a kind's pools counts only where
//! a spawn the scene reaches names it (or a body it reaches passes it to a
//! callee that may spawn into it), as its size up to two (a literal size
//! or a top-level `let` of one), however many `spawn` statements name it,
//! every pool of the kind so counted adding up (review rv136 F2); its
//! single slot counts one where a spawn the scene reaches names no pool,
//! a pooled kind's included (question 632 (a); 03 ▸ Single kinds). A map
//! chosen from a set (`map LEVELS[i]`) and a pool sized by anything else
//! are not followed, so the warning can be missed there.

use std::collections::{BTreeSet, HashMap};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Arg, Item, ItemKind, Node, Place};
use ldh_syntax::{NodeKind, SyntaxNode};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

/// An item a body belongs to. A test may share its scene's name, so a
/// name alone does not tell their bodies apart.
type Caller<'a> = (ItemKind, &'a str);

/// What the whole program declares that the rule reads; D-SCENE-NOT-CURRENT
/// reads the same kinds a scene can hold (scene_current.rs), and the
/// sprite cycle the kinds it can show and the pools that can hold members
/// there (sprites_cycle.rs).
#[derive(Default)]
pub(crate) struct Facts<'a> {
    /// Each actor kind's sprite and the kinds its body spawns.
    actors: HashMap<&'a str, (Option<&'a str>, Vec<&'a str>)>,
    /// The kinds each map's legend spawns.
    maps: HashMap<&'a str, Vec<&'a str>>,
    /// Each pool's size, where it is a literal or a `let` of one.
    pool_sizes: HashMap<&'a str, u64>,
    /// Each top-level `let` whose value is an integer literal.
    consts: HashMap<&'a str, u64>,
    /// Each proc's and task's kind and spawns.
    callables: HashMap<&'a str, (ItemKind, Vec<&'a str>)>,
    /// The procs and tasks each item's body calls.
    calls: HashMap<Caller<'a>, Vec<&'a str>>,
    /// The declared pools each item's body passes as an argument to a
    /// callee that may spawn into it.
    passed: HashMap<Caller<'a>, Vec<&'a str>>,
    /// The declared pools each item's body spawns into by name.
    spawns_into: HashMap<Caller<'a>, Vec<&'a str>>,
    /// The kinds each item's body spawns naming no pool, which fill the
    /// kind's single slot even where it has a pool (question 632 (a)).
    spawns_single: HashMap<Caller<'a>, Vec<&'a str>>,
}

/// Whether `call`, in file `file`, is a call of a `fn` or a built-in,
/// neither of which can spawn into a pool it is passed (03 ▸ Pool
/// parameters: "spawning or killing makes the callee a `proc` or a
/// `task`"). A std member's callee, `shmup.nearest` as an expression or a
/// statement's place, carries its declaration's resolution as a bare name
/// does (args.rs ▸ declared_call; review rv67c F7); only a bare name is
/// read as a built-in by its text.
fn reads_only(program: &CheckedProgram<'_>, file: usize, call: Node<'_>) -> bool {
    let callee = match call.kind() {
        NodeKind::CallExpr => call
            .children()
            .next()
            .filter(|c| matches!(c.kind(), NodeKind::NameRef | NodeKind::FieldExpr)),
        NodeKind::CallStmt => call.child(NodeKind::Place),
        _ => None,
    };
    callee.is_some_and(|at| match program.resolutions.get(&NodeKey::of(file, at)) {
        Some(r) => matches!(r, Resolution::Builtin | Resolution::Item(Def::Fn)),
        // A built-in's call records no resolution (expr.rs ▸ call).
        None => {
            let bare = at.kind() == NodeKind::NameRef || Place(at).segments().is_empty();
            bare && at
                .words()
                .next()
                .is_some_and(|w| crate::builtins::CALLABLES.contains(&w.text))
        }
    })
}

/// The declared pools passed as arguments under `n`, in file `file`, to
/// any callee but a `fn` or a built-in: `shots` in `fire(shots)`, a pool
/// parameter's "spawns into" fact being attributed at the call to the pool
/// passed (03 ▸ Pool parameters), and every pool an argument in
/// parentheses or an `if` can be (pool_param.rs ▸ arg_names). The
/// checker's resolution decides, so a local named like a pool is not one.
fn passed_pools<'a>(program: &CheckedProgram<'_>, file: usize, n: Node<'a>) -> Vec<&'a str> {
    n.node
        .descendants()
        .into_iter()
        .map(|d| Node::new(d, n.source))
        .filter(|call| !reads_only(program, file, *call))
        .filter_map(|call| call.child(NodeKind::Args))
        .flat_map(|args| args.children().filter_map(Arg::cast))
        .filter_map(|a| a.value())
        .flat_map(crate::pool_param::arg_names)
        .filter(|at| {
            matches!(
                program.resolutions.get(&NodeKey::of(file, *at)),
                Some(Resolution::Item(Def::Pool))
            )
        })
        .filter_map(|at| at.words().next().map(|w| w.text))
        .collect()
}

/// The procs and tasks the calls under `n`, in file `file`, resolve to:
/// `fill` in `fill()` and in `await fill()`. The checker's resolution
/// decides, so a local, a parameter or a field named like a proc (`fill`
/// in `fill.push(1)`) is never followed.
fn called<'a>(program: &CheckedProgram<'_>, file: usize, n: Node<'a>) -> Vec<&'a str> {
    let callee = |d: &'a SyntaxNode| -> Option<Node<'a>> {
        let call = Node::new(d, n.source);
        let place = match d.kind {
            NodeKind::CallStmt => call.child(NodeKind::Place),
            NodeKind::AwaitStmt | NodeKind::AwaitExpr => call
                .child(NodeKind::WaitExpr)
                .and_then(|w| w.child(NodeKind::Place)),
            NodeKind::CallExpr => {
                return call
                    .children()
                    .next()
                    .filter(|c| c.kind() == NodeKind::NameRef);
            }
            _ => None,
        }?;
        Place(place).segments().is_empty().then_some(place)
    };
    n.node
        .descendants()
        .into_iter()
        .filter_map(callee)
        .filter(|at| {
            matches!(
                program.resolutions.get(&NodeKey::of(file, *at)),
                Some(Resolution::Item(Def::Proc | Def::Task))
            )
        })
        .filter_map(|at| at.words().next().map(|w| w.text))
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

/// Where the spawns under `n` put a member: the declared pool a spawn
/// names (`dots` in `spawn Dot() in dots`), and, for a spawn naming none
/// (a legend's entry, or `spawn Dot()`), its kind's single slot, which
/// every kind has, a pooled one included (rulings ▸ Ninety-fourth round 4,
/// question 632 (a)). A name among `params`, the enclosing callable's, is
/// its pool parameter, whose pool is the one passed at each call
/// ([`passed_pools`]). The pools, then the kinds whose single slot.
fn spawn_targets<'a>(
    program: &CheckedProgram<'a>,
    n: Node<'a>,
    params: &[&str],
) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut out = Vec::new();
    let mut singles = Vec::new();
    for d in n.node.descendants() {
        if !matches!(
            d.kind,
            NodeKind::SpawnStmt | NodeKind::SpawnExpr | NodeKind::LegendEntry
        ) {
            continue;
        }
        let words: Vec<_> = Node::new(d, n.source).words().collect();
        let Some(at) = words.iter().position(|w| w.text == "spawn") else {
            continue;
        };
        let Some(kind) = words.get(at + 1).map(|w| w.text) else {
            continue;
        };
        let named = words
            .get(at + 2)
            .filter(|w| w.text == "in")
            .and(words.get(at + 3))
            .map(|w| w.text);
        match named {
            Some(p) if params.contains(&p) => {}
            Some(p) => {
                if let Some((&name, _)) = program.symbols.pools.get_key_value(p) {
                    out.push(name);
                }
            }
            None => singles.push(kind),
        }
    }
    (out, singles)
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
    pub(crate) fn collect(program: &CheckedProgram<'a>) -> Self {
        let mut f = Facts::default();
        let mut pools: Vec<(&'a str, &'a str)> = Vec::new();
        for (file, parse) in program.files.iter().enumerate() {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                f.calls
                    .insert((item.kind, name), called(program, file, item_node(&item)));
                f.passed.insert(
                    (item.kind, name),
                    passed_pools(program, file, item_node(&item)),
                );
                let params: Vec<&str> = match item.kind {
                    ItemKind::Proc | ItemKind::Task | ItemKind::Fn => program
                        .symbols
                        .callables
                        .get(name)
                        .map(|c| c.params.iter().map(|p| p.name).collect())
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                let (into, single) = spawn_targets(program, item_node(&item), &params);
                f.spawns_into.insert((item.kind, name), into);
                f.spawns_single.insert((item.kind, name), single);
                match item.kind {
                    ItemKind::Proc | ItemKind::Task => {
                        f.callables
                            .insert(name, (item.kind, spawned(item_node(&item))));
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
    pub(crate) fn held(&self, scene: &Item<'a>) -> BTreeSet<&'a str> {
        self.reach(scene).0
    }

    /// The kinds scene `scene` can show: those it can hold, and the kinds
    /// of the declared pools it, those actors or those callables pass as an
    /// argument, since a callee may spawn into a pool it is passed (03 ▸
    /// Pool parameters: the OAM bound sees through the call).
    pub(crate) fn shown(
        &self,
        scene: &Item<'a>,
        syms: &crate::symbols::Symbols<'a>,
    ) -> BTreeSet<&'a str> {
        let (mut kinds, callers) = self.reach(scene);
        for caller in callers {
            for pool in self.passed.get(&caller).into_iter().flatten() {
                if let Some(p) = syms.pools.get(pool) {
                    kinds.insert(p.kind);
                }
            }
        }
        kinds
    }

    /// Each actor kind's sprite, where it names one.
    pub(crate) fn sprite_of(&self, kind: &str) -> Option<&'a str> {
        self.actors.get(kind).and_then(|(s, _)| *s)
    }

    /// Pool `pool`'s size, where it is a literal or a `let` of one.
    pub(crate) fn pool_size(&self, pool: &str) -> Option<u64> {
        self.pool_sizes.get(pool).copied()
    }

    /// The declared pools that can hold members in scene `scene`: those
    /// the bodies it reaches (its own, its handlers', its map's legend, the
    /// actors it can hold and the procs and tasks any of them calls) spawn
    /// into or pass to a callee that may spawn into them. A scene starts
    /// with its pools empty (04 §3, phase 5), so no other pool holds a
    /// member there.
    pub(crate) fn pools(&self, scene: &Item<'a>) -> BTreeSet<&'a str> {
        let mut out = BTreeSet::new();
        for caller in self.reach(scene).1 {
            out.extend(self.spawns_into.get(&caller).into_iter().flatten());
            out.extend(self.passed.get(&caller).into_iter().flatten());
        }
        out
    }

    /// The kinds whose single slot can hold a member in scene `scene`: those
    /// the bodies it reaches spawn naming no pool (question 632 (a)). A
    /// kind with no pool has only that slot, and counts it wherever it is
    /// kept or shown; this matters for a kind that has a pool too.
    pub(crate) fn singles(&self, scene: &Item<'a>) -> BTreeSet<&'a str> {
        let mut out = BTreeSet::new();
        for caller in self.reach(scene).1 {
            out.extend(self.spawns_single.get(&caller).into_iter().flatten());
        }
        out
    }

    /// The kinds `scene` can hold, and every body the walk reached: the
    /// scene's, its map's, its actors' and the callables any of them
    /// calls.
    fn reach(&self, scene: &Item<'a>) -> (BTreeSet<&'a str>, Vec<Caller<'a>>) {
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
        let mut callers: Vec<Caller<'a>> =
            vec![(ItemKind::Scene, scene.name().map_or("", |n| n.text))];
        let mut visited = BTreeSet::new();
        // The map's legend is a body the scene reaches too.
        let mut reached: Vec<Caller<'a>> = map.map(|m| (ItemKind::Map, m)).into_iter().collect();
        loop {
            // Each caller's callees, and theirs, add their spawns.
            while let Some(caller) = callers.pop() {
                reached.push(caller);
                for callee in self.calls.get(&caller).into_iter().flatten() {
                    if let Some((kind, spawns)) = self.callables.get(*callee)
                        && visited.insert(*callee)
                    {
                        todo.extend(spawns.iter().copied());
                        callers.push((*kind, callee));
                    }
                }
            }
            let Some(kind) = todo.pop() else { break };
            if held.insert(kind) {
                if let Some((_, more)) = self.actors.get(kind) {
                    todo.extend(more.iter().copied());
                }
                callers.push((ItemKind::Actor, kind));
            }
        }
        (held, reached)
    }
}

/// W-PARTS-SHARED for every scene of the program.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let syms = &program.symbols;
    if syms.sprite_parts.is_empty() {
        return Vec::new();
    }
    let facts = Facts::collect(program);
    let mut out = Vec::new();
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let Some(name) = scene.name() else { continue };
            let mut counts: HashMap<&str, u64> = HashMap::new();
            let (pools, singles) = (facts.pools(&scene), facts.singles(&scene));
            // What every pool of each kind the scene can spawn into holds,
            // each counting up to two (04 Revision 141: "every pool of its
            // kind"; review rv136 F2: `KindSig::pool` is only the last
            // declared).
            let mut pooled: HashMap<&str, u64> = HashMap::new();
            for &p in &pools {
                if let Some(sig) = syms.pools.get(p) {
                    let size = facts.pool_sizes.get(p).map_or(1, |&n| n.min(2));
                    *pooled.entry(sig.kind).or_default() += size;
                }
            }
            for kind in facts.held(&scene) {
                let Some((Some(sprite), _)) = facts.actors.get(kind) else {
                    continue;
                };
                if !syms.sprite_parts.contains_key(sprite) {
                    continue;
                }
                // A pooled kind's pool counts where a reached spawn names
                // it, and its single slot where a spawn naming no pool
                // fills it (question 632 (a)).
                let slots = match syms.kinds.get(kind).and_then(|k| k.pool) {
                    None => 1,
                    Some(_) => {
                        pooled.get(kind).copied().unwrap_or(0) + u64::from(singles.contains(kind))
                    }
                };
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
