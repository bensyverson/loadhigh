//! Sprite cycling and the object table (04 §7 ▸ Sprites; rulings ▸
//! Thirty-first round 2; 03 ▸ hardware limits). On the `dmg` target a
//! sprite is one or more 8×16 objects, the table holds 40 and a line shows
//! 10. A scene's `sprites cycle keep K, …` names kinds (D-UNKNOWN-NAME for
//! any other name, with the nearest kinds, as `raster` names a band); the
//! sum of the kept kinds' capacities × objects per sprite over 40 is
//! D-CYCLE-KEEP-OVER, and over 10 W-CYCLE-KEEP-LINE; a kind the scene can
//! show whose one sprite needs more than the kept kinds leave of 40 is
//! D-CYCLE-ACTOR-TOO-BIG (rulings ▸ Seventy-seventh round 1), all three at
//! the `sprites cycle` line. A scene with no cycle whose kinds' capacities
//! can exceed the table is W-OAM-OVERSUBSCRIBED; the kinds it can show are
//! parts_shared.rs ▸ Facts::shown's.
//!
//! A sprite `W`x`H` is ⌈W/8⌉ × ⌈H/16⌉ objects (09 ▸ Metasprites: rows of 8
//! or 16 stacked); a kind with no sprite shows none. A single kind has one
//! slot, and so does a pooled kind, which counts it where a spawn naming no
//! pool can fill it in the scene (question 632 (a)); a pool sized by anything but a literal or a top-level `let` of
//! one is not counted, so a warning can be missed there, as W-PARTS-SHARED
//! misses it. A pool counts in a scene only where the scene can spawn into
//! it (parts_shared.rs ▸ Facts::pools): a scene starts with its pools
//! empty (04 §3, phase 5; 04 §7, Revision 141), so another scene's pool of
//! a kept kind takes no room in this one's keep.

use std::collections::{BTreeSet, HashMap};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Item, ItemKind};

use crate::nearest::closest;
use crate::parts_shared::Facts;
use crate::program::CheckedProgram;
use crate::symbols::Def;

/// The object table's entries (the profile's figures).
const TABLE: u64 = 40;
/// The objects a line shows.
const LINE: u64 = 10;

/// What the rules read of the program's declarations.
struct Decls<'a> {
    facts: Facts<'a>,
    /// Each sprite's objects.
    objects: HashMap<&'a str, u64>,
    /// The actor kinds, in declaration order.
    kinds: Vec<&'a str>,
    /// The pools and their kinds, in declaration order.
    pools: Vec<(&'a str, &'a str)>,
}

/// The slots that can hold members in a scene: the declared pools, and
/// the pooled kinds whose single slot a spawn naming no pool fills.
struct Room<'s> {
    pools: &'s BTreeSet<&'s str>,
    singles: &'s BTreeSet<&'s str>,
}

/// The objects of a sprite `W`x`H`, written as one size token.
fn objects(size: &str) -> Option<u64> {
    let (w, h) = size.split_once('x')?;
    let (w, h): (u64, u64) = (w.parse().ok()?, h.parse().ok()?);
    Some(w.div_ceil(8) * h.div_ceil(16))
}

impl<'a> Decls<'a> {
    fn collect(program: &CheckedProgram<'a>) -> Self {
        let mut d = Decls {
            facts: Facts::collect(program),
            objects: HashMap::new(),
            kinds: Vec::new(),
            pools: Vec::new(),
        };
        for parse in program.files {
            for item in parse.file().items() {
                let Some(name) = item.name().map(|n| n.text) else {
                    continue;
                };
                match item.kind {
                    ItemKind::Sprite => {
                        let size = item
                            .syntax()
                            .significant_tokens()
                            .find(|t| t.kind == TokenKind::Size)
                            .and_then(|t| objects(t.text(item.source_text())));
                        if let Some(n) = size {
                            d.objects.insert(name, n);
                        }
                    }
                    ItemKind::Actor => d.kinds.push(name),
                    ItemKind::Pool => {
                        if let Some(p) = program.symbols.pools.get(name) {
                            d.pools.push((name, p.kind));
                        }
                    }
                    _ => {}
                }
            }
        }
        d
    }

    /// Kind `kind`'s objects at once and their terms (`Boss 8`, `pool
    /// guards 18 × 2`): its sprite's objects in each of its slots, a pool's
    /// counted where its size is known and it is among `pools`, those that
    /// can hold members in the scene (parts_shared.rs ▸ Facts::pools), and
    /// a pooled kind's single slot where it is among `singles`, the kinds
    /// a spawn naming no pool fills there (question 632 (a)). None for a
    /// kind that shows none.
    fn count(&self, kind: &str, single: bool, room: &Room<'_>) -> Option<(u64, Vec<String>)> {
        let per = *self.objects.get(self.facts.sprite_of(kind)?)?;
        if per == 0 {
            return None;
        }
        if single {
            return Some((per, vec![format!("{kind} {per}")]));
        }
        let (pools, singles) = (room.pools, room.singles);
        let mut total = 0;
        let mut terms = Vec::new();
        if singles.contains(kind) {
            total += per;
            terms.push(format!("{kind} {per}"));
        }
        let here = |(p, k): &&(&str, &str)| *k == kind && pools.contains(p);
        for (pool, _) in self.pools.iter().filter(here) {
            let Some(cap) = self.facts.pool_size(pool) else {
                continue;
            };
            total += cap * per;
            terms.push(format!("pool {pool} {cap} × {per}"));
        }
        (!terms.is_empty()).then_some((total, terms))
    }

    /// The sum of `kinds`' objects in a scene whose slots that can hold
    /// members are `room`'s, and its terms, each kind once, in the order
    /// given.
    fn sum(
        &self,
        program: &CheckedProgram<'a>,
        kinds: &[&'a str],
        room: &Room<'_>,
    ) -> (u64, String) {
        let mut total = 0;
        let mut terms = Vec::new();
        let mut seen = Vec::new();
        for &kind in kinds {
            if seen.contains(&kind) {
                continue;
            }
            seen.push(kind);
            let single = program
                .symbols
                .kinds
                .get(kind)
                .is_none_or(|k| k.pool.is_none());
            if let Some((n, t)) = self.count(kind, single, room) {
                total += n;
                terms.extend(t);
            }
        }
        (total, terms.join(", "))
    }
}

/// The diagnostics of every scene's sprites.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut d: Option<Decls<'_>> = None;
    let mut out = Vec::new();
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            let decls = d.get_or_insert_with(|| Decls::collect(program));
            out.extend(scene_sprites(program, parse, decls, &scene));
        }
    }
    out
}

fn scene_sprites<'a>(
    program: &CheckedProgram<'a>,
    parse: &'a ldh_syntax::Parse,
    decls: &Decls<'a>,
    scene: &Item<'a>,
) -> Vec<Diagnostic> {
    let Some(name) = scene.name() else {
        return Vec::new();
    };
    let label = format!("scene {}", name.text);
    let catalog = |code, start: usize, end: usize, args: &[(&str, &str)]| {
        Diagnostic::from_catalog(code, parse.span(start, end), args)
            .expect("08's template, filled with its holes")
            .with_item(label.clone())
    };
    let mut out = Vec::new();
    let (pools, singles) = (decls.facts.pools(scene), decls.facts.singles(scene));
    let room = Room {
        pools: &pools,
        singles: &singles,
    };
    // A second line is D-SETTING-TWICE (voices.rs); the first rules.
    let Some(cycle) = scene.sprites_setting() else {
        let mut shown: Vec<&str> = decls
            .facts
            .shown(scene, &program.symbols)
            .into_iter()
            .collect();
        shown.sort_by_key(|k| decls.kinds.iter().position(|d| d == k));
        let (count, sum) = decls.sum(program, &shown, &room);
        if count > TABLE {
            let (start, end) = (name.token.start, name.token.end());
            let n = count.to_string();
            let args = [
                ("scene", name.text),
                ("count", n.as_str()),
                ("sum", sum.as_str()),
            ];
            out.push(catalog(Code::OamOversubscribed, start, end, &args));
        }
        return out;
    };
    let mut kept = Vec::new();
    for k in cycle.kept() {
        if program.symbols.def(k.text) == Some(Def::Kind) {
            kept.push(k.text);
            continue;
        }
        let span = parse.span(k.token.start, k.token.end());
        let near = closest(k.text, decls.kinds.iter().copied()).join(", ");
        out.push(crate::raster::unknown(k.text, &near, span).with_item(label.clone()));
    }
    let (count, sum) = decls.sum(program, &kept, &room);
    let (start, end) = cycle.0.range();
    let code = match count {
        n if n > TABLE => Some(Code::CycleKeepOver),
        n if n > LINE => Some(Code::CycleKeepLine),
        _ => None,
    };
    if let Some(code) = code {
        let n = count.to_string();
        let args = [
            ("scene", name.text),
            ("count", n.as_str()),
            ("sum", sum.as_str()),
        ];
        out.push(catalog(code, start, end, &args));
    }
    // Over the table the keep is the one error: every kind would follow.
    if count > TABLE {
        return out;
    }
    let taken = count.to_string();
    for (kind, per) in too_big(program, decls, scene, &kept, TABLE - count) {
        let objects = format!("{per} object{}", if per == 1 { "" } else { "s" });
        let args = [
            ("kind", kind),
            ("objects", objects.as_str()),
            ("scene", name.text),
            ("kept", taken.as_str()),
        ];
        out.push(catalog(Code::CycleActorTooBig, start, end, &args));
    }
    out
}

/// D-CYCLE-ACTOR-TOO-BIG's kinds (rulings ▸ Seventy-seventh round 1): each
/// kind scene `scene` can show, in declaration order, whose one sprite
/// needs more than `room` objects, with its objects. A kept kind is never
/// one: its objects are counted in what the keep takes, so it always has
/// its place (and a keep over the table is D-CYCLE-KEEP-OVER).
fn too_big<'a>(
    program: &CheckedProgram<'a>,
    decls: &Decls<'a>,
    scene: &Item<'a>,
    kept: &[&'a str],
    room: u64,
) -> Vec<(&'a str, u64)> {
    let shown = decls.facts.shown(scene, &program.symbols);
    decls
        .kinds
        .iter()
        .filter(|k| shown.contains(*k) && !kept.contains(k))
        .filter_map(|&k| Some((k, *decls.objects.get(decls.facts.sprite_of(k)?)?)))
        .filter(|&(_, per)| per > room)
        .collect()
}
