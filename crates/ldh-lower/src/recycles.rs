//! A spawn into a full `recycle` pool on the ROM (04 ▸ 3 ▸ Recycling
//! pools; leaf aDB6to): the pool's spawn order, kept where code's spawns
//! fill the pool, and what the ROM does not build of the replacement,
//! refused by name.
//!
//! The replacement is [`ldh_ir::lir::Op::Recycle`] before the spawn's
//! arguments, then the spawn: the interpreter replaces the oldest member,
//! reserving its slot for the new one, before it evaluates the arguments
//! (ldh-interp lifecycle.rs ▸ spawn_in), so an argument reading the pool
//! (`count`, a walk in a `fn`) or a reference to the replaced member sees
//! it gone. Between the two the slot is free rather than reserved, which
//! no reader tells apart (each skips both). An argument can run a `proc`,
//! through a record's or a payload's default it leaves out (03 ▸ Records;
//! review rv159 L1), and a spawn there into the same pool would take the
//! freed slot, where the interpreter's takes the next oldest; but such a
//! `proc` returns a value, so it is a K1 routine, in which the ROM lowers
//! no spawn, so on the ROM nothing between the two could spawn; a proc
//! placed in its caller (placed.rs) can, so a spawn whose arguments run a
//! proc that spawns is refused by name ([`arguments_spawn`]). A spawn that may replace a member whose code is running
//! is found through those defaults too (reach.rs). The replaced member,
//! never running, has its waiting trails' `finally` bodies run first, by
//! their abort entries (ldh-gb recycle.rs; ldh-interp replaced.rs ▸
//! recycle; patterns.md Errata 225). A reference held across the
//! replacement reads `none` (recycle_refs.rs).

use ldh_ir::ast::{self, StmtKind, Trigger};
use ldh_ir::lir::Symbol;

use crate::model::Model;
use crate::statics::{GroupSrc, place};

/// Each `recycle` pool code's spawns fill gets its spawn order among the
/// program words: a count byte, then a slot index per member, in a page.
pub(crate) fn place_orders(
    m: &Model<'_>,
    groups: &mut [GroupSrc],
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) {
    for g in groups.iter_mut() {
        let Some(pool) = g.pool else { continue };
        if !g.by_code || !m.p.pools[pool.index()].recycle {
            continue;
        }
        let bytes = g.capacity + 1;
        let address = place(at, bytes, page);
        words.push(Symbol {
            name: format!("wOrder_{}", m.p.pools[pool.index()].name),
            address,
            bytes,
        });
        g.order = Some(address);
    }
}

/// Whether an argument of `spawn`, or a default one leaves out, runs a
/// proc that spawns.
pub(crate) fn arguments_spawn(m: &Model<'_>, spawn: &ast::Spawn) -> bool {
    let mut found = false;
    let mut reach = ldh_ir::reach::Reach::new(m.p, &|_| false);
    for a in &spawn.args {
        reach.walk_expr(&a.value, &mut |s| {
            ldh_ir::spawns::spawns_of(s, &mut |_| found = true);
        });
    }
    found
}

/// Whether a scene's map has spawn points that fill `pool`: a replaced
/// point's actor would spend its point (05 ▸ Spawn points in maps), which
/// the ROM's points do not do.
pub(crate) fn points_fill(m: &Model<'_>, pool: ast::PoolId) -> bool {
    let profile = m.profile();
    (0..m.scenes.len())
        .filter_map(|si| crate::scene_maps::options(m, si))
        .flat_map(|(maps, _)| maps)
        .filter_map(|a| match &m.p.assets.get(a.index())?.data {
            ast::AssetData::Map(d) => Some(d),
            _ => None,
        })
        .filter(|d| crate::points::has_points(profile, d))
        .any(|d| d.spawns.iter().any(|s| s.pool == Some(pool)))
}

/// Whether `spawn`, into `pool`, can run while a member of `pool` has a
/// trail running up the stack, so that the member it replaces may be
/// running (04 ▸ 3, Revision 216: the spawner itself, or an emitter whose
/// handler spawns): the statement is reached from the code of `pool`'s
/// kind, through calls and through the handlers of every event that code
/// emits, and theirs in turn.
pub(crate) fn may_replace_running(m: &Model<'_>, pool: ast::PoolId, spawn: &ast::Spawn) -> bool {
    let p = m.p;
    let kind = &p.kinds[p.pools[pool.index()].kind.index()];
    let mut work: Vec<&ast::Block> = kind.handlers.iter().map(|h| &h.body.block).collect();
    work.push(&kind.script.block);
    let mut events: Vec<ast::EventId> = Vec::new();
    let mut found = false;
    while let Some(b) = work.pop() {
        let mut emitted = Vec::new();
        crate::reach::visit_reach(m, b, &mut |s| {
            if let StmtKind::Emit { event, .. } = &s.kind {
                emitted.push(*event);
            }
            ldh_ir::spawns::spawns_of(s, &mut |x| found |= std::ptr::eq(x, spawn));
        });
        if found {
            return true;
        }
        for e in emitted {
            if events.contains(&e) {
                continue;
            }
            events.push(e);
            let handlers = p
                .kinds
                .iter()
                .flat_map(|k| &k.handlers)
                .chain(p.scenes.iter().flat_map(|s| &s.handlers));
            work.extend(
                handlers
                    .filter(|h| matches!(&h.trigger, Trigger::Event { event, .. } if *event == e))
                    .map(|h| &h.body.block),
            );
        }
    }
    false
}
