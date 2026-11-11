//! D-TILE-AT-TILESETS (03 ▸ Asset handles; rulings ▸ Twelfth round 4 and
//! 8, Forty-third round 3): `tile_at(m, …)` and `settile(m, …)` through a
//! map handle need every map the handle can hold to share one tileset.
//! `props_at` needs none (08's remedy).
//!
//! What a handle can hold is read from the source, once, after the walk:
//! a map's declared name; a `map` parameter holds what each call of its
//! callable passes it (positionally or by label) and its default; a `fn`
//! returning `map` holds what its `return`s give; an element of a
//! top-level `let` array of maps holds any of them; `Level.map`, and bare
//! `map` inside scene `Level`, hold what `Level` can show (its `map NAME`
//! or `map LETARRAY[i]`). A local, a `var`, a field and anything else add
//! nothing, the silent side: the rule fires only where two maps the
//! analysis does see have two tilesets. A handle named directly is
//! tiles.rs's case, which types the result instead. tiles.rs reads one
//! file, and so does a map's tileset here; the handles are followed
//! across files. What a handle holds is tile_flow.rs's.
//!
//! One diagnostic per cause and callable (rulings ▸ Forty-seventh round
//! 5): an indexed handle's cause is its array (`LEVELS[i]`, `LEVELS[j]`
//! and `LEVELS[i + 1]` are one), a call's is its `fn`, and any other
//! handle's is its text.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, Item, Node};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
pub(crate) use crate::tile_flow::call_parts;
use crate::tile_flow::{Ctx, Facts, Held};
use crate::ty::AssetKind;

/// A use to judge: the call's name, its handle argument and where it is.
struct Use<'a> {
    call: &'static str,
    handle: Expr<'a>,
    ctx: Ctx<'a>,
}

/// The `tile_at` and `settile` calls whose map argument is not a map's
/// declared name.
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
                let Some(handle) = args.first().and_then(|a| a.value()) else {
                    continue;
                };
                if let Expr::Name(n) = handle
                    && let Some(Resolution::Item(Def::Asset(AssetKind::Map))) =
                        program.resolutions.get(&NodeKey::of(file, n.0))
                {
                    continue;
                }
                out.push(Use {
                    call,
                    handle,
                    ctx: Ctx { file, item },
                });
            }
        }
    }
    out
}

/// "a (tiles x) and b (tiles y)": one map per tileset, in declaration
/// order.
fn options(maps: &[(&str, &str)]) -> String {
    let parts: Vec<String> = maps
        .iter()
        .map(|(m, s)| format!("{m} (tiles {s})"))
        .collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => parts.concat(),
    }
}

/// The item label diagnostics carry: `proc probe`, or `actor Hero,
/// handler every frame` inside a handler.
pub(crate) fn label(item: &Item<'_>, at: usize) -> String {
    let words = item.item_words();
    let base = format!(
        "{} {}",
        words.first().map_or("", |w| w.text),
        item.name().map_or("", |n| n.text)
    );
    for h in item.handlers() {
        let (start, end) = h.0.range();
        if (start..end).contains(&at) {
            return format!("{base}, handler {}", h.trigger().map_or("", |t| t.0.text()));
        }
    }
    base
}

/// D-TILE-AT-TILESETS once per handle and callable, at the first `tile_at`
/// or `settile` (counting the others) whose handle can
/// hold maps of two tilesets.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let uses = uses(program);
    if uses.is_empty() {
        return Vec::new();
    }
    let facts = Facts::collect(program);
    let solved = facts.solve();
    // Once per handle and callable, at its first use in source order, the
    // others counted (rulings ▸ Forty-seventh round 5): one change, which
    // maps are passed, cures them all.
    let mut causes: Vec<(Use<'_>, String, usize)> = Vec::new();
    let mut index: HashMap<(usize, usize, String), usize> = HashMap::new();
    for u in uses {
        let mut held = Held::default();
        facts.held(u.ctx, u.handle, &mut held);
        let mut maps = held.maps;
        for s in &held.slots {
            maps.extend(solved.get(s).into_iter().flatten().copied());
        }
        let mut sets: Vec<(&str, &str)> = Vec::new();
        for m in maps {
            if let (name, Some(set)) = facts.maps[m]
                && !sets.iter().any(|(_, s)| *s == set)
            {
                sets.push((name, set));
            }
        }
        if sets.len() < 2 {
            continue;
        }
        let (item_at, _) = Node::new(u.ctx.item.syntax(), u.ctx.item.source_text()).range();
        let key = (u.ctx.file, item_at, facts.cause(u.ctx, u.handle));
        match index.get(&key) {
            Some(&i) => causes[i].2 += 1,
            None => {
                index.insert(key, causes.len());
                causes.push((u, options(&sets), 0));
            }
        }
    }
    causes
        .into_iter()
        .map(|(u, options, more)| diagnostic(program, &u, &options, more))
        .collect()
}

/// D-TILE-AT-TILESETS at use `u`, whose handle can hold `options` (one
/// map per tileset), counting `more` other uses of the handle in its
/// callable.
fn diagnostic(program: &CheckedProgram<'_>, u: &Use<'_>, options: &str, more: usize) -> Diagnostic {
    let parse = &program.files[u.ctx.file];
    let (start, end) = u.handle.syntax().range();
    let text = u.handle.syntax().text().trim();
    let args = [("call", u.call), ("map", text), ("options", options)];
    let span = parse.span(start, end);
    let d = if more == 0 {
        Diagnostic::from_catalog(Code::TileAtTilesets, span, &args)
    } else {
        let more = crate::scene_current::more_places(more);
        let item = format!(
            "{} {}",
            u.ctx.item.item_words().first().map_or("", |w| w.text),
            u.ctx.name()
        );
        let mut all = args.to_vec();
        all.extend([("more", more.as_str()), ("item", item.as_str())]);
        Diagnostic::from_catalog_also(Code::TileAtTilesets, span, &all)
    };
    d.expect("08's template, filled with its holes")
        .with_item(label(&u.ctx.item, start))
}
