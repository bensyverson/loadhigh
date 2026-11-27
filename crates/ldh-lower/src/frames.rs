//! K1's static frames (patterns.md K1, K2; 06 ▸ Frames): each `proc` and
//! `fn` that never waits has one fixed WRAM area for its arguments, its
//! value and its locals, which a call fills and the callee reads. A scalar
//! argument is copied in; an `inout`, actor, record or array argument
//! arrives by address, a two-byte `rarg` (S7's std.platformer: "Body and v2
//! arrive by address", fixtures/roms/s7/include/platformer.inc). The call graph is acyclic
//! (04 §5), so one frame per callable holds every activation.
//!
//! A task (T18) is lowered once per call site, so each `await` of one has
//! a frame of its own, laid out as a callable's, which holds its
//! parameters and locals across its waits (patterns.md Errata 38): one
//! frame for every activation of that call site, which holds while the
//! awaiting owner has one instance (a scene, or a kind with a single
//! slot; code.rs refuses a pooled one).
//!
//! A frame wider than a page is placed page-aligned and may cross one
//! (Ben's ruling, 2026-11-21; 06 ▸ Frames, Revision 1305): its slots are
//! named by their full 16-bit `Abs` addresses, a scalar's bytes step by
//! `inc hl` where they cross (ldh-gb's `step_hl`), and every pointer that
//! holds the address of a place in one is named in `Program::crossing`
//! so `rarg` carries into the high byte (crossing.rs). A frame that fits
//! a page emits exactly as before.

use std::collections::HashMap;

use ldh_ir::ast::{self, CallableKind, Origin, Pass};
use ldh_ir::lir::Symbol;

use crate::composite::{Leaf, is_composite, leaves, size};
use crate::model::Model;
use crate::statics::{Slot, visit};

/// The static type of an actor a parameter names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActorTy {
    /// A kind, by its walk index.
    Kind(usize),
    /// Any kind conforming to the protocol.
    Protocol(ast::ProtocolId),
}

/// Where a callee finds one parameter.
#[derive(Clone, Debug)]
pub(crate) enum Param {
    /// A scalar, copied into the frame.
    Value(Slot),
    /// The two bytes at `at` hold the argument's address: an `inout`
    /// place's, an actor's slot (`actor`), or a record's or vector's. A
    /// record or vector passed by value has a `scratch` slot in the frame,
    /// which an argument that is no one place's leaves is copied into and
    /// passed by (review rv124 F2). An array, passed as a record is
    /// (patterns.md Errata 133), also has a two-byte `cursor`, the address
    /// of the element a computed index reads (array_args.rs).
    Ptr {
        at: u16,
        leaves: Vec<Leaf>,
        actor: Option<ActorTy>,
        scratch: Option<Slot>,
        cursor: Option<u16>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub params: Vec<Param>,
    /// By local slot; None for a local no leaf type has (refused at use).
    pub locals: Vec<Option<Slot>>,
    /// The value a `fn` (or a `proc` with a result) returns into.
    pub ret: Option<Slot>,
    /// A task's counters of its `repeat`s that can wait and ends of its
    /// range `for`s that can wait, at their addresses (repeats.rs).
    pub repeats: crate::repeats::Counters,
    /// A shared task's return index (shares.rs): which `await` of the
    /// trail its exit goes back to, 1 on, stored by each before it jumps
    /// in. None for a copied task's frame, a `proc`'s or a `fn`'s.
    pub back: Option<u16>,
    /// A task's map parameters, by index, and the maps this call site's
    /// arguments name (map_args.rs), where the frame is a call site's; empty
    /// for a routine's frame and for one no site gave names.
    pub maps: Vec<(usize, Vec<crate::map_args::MapArg>)>,
}

/// Whether calls of `c` run its body in place (a `proc` with no
/// parameters, locals or value, as Pong's are; stmts.rs ▸ call_stmt)
/// rather than through K1.
pub(crate) fn inlined(c: &ast::CallableDecl) -> bool {
    c.kind == CallableKind::Proc
        && c.params.is_empty()
        && c.body.locals.is_empty()
        && c.returns == ast::Type::Unit
}

/// The symbol of callable `id`'s static frame.
pub(crate) fn frame_symbol(id: usize, name: &str) -> String {
    format!("wFr{id}_{name}")
}

/// One frame per callable K1 calls, placed from `*at`: each callable's
/// frame, or why it has none.
pub(crate) fn frames(
    m: &Model<'_>,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) -> Vec<Result<Frame, String>> {
    let live = crate::live_callables::reached(m);
    let frames =
        m.p.callables
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if c.kind == CallableKind::Task {
                    return Err("a call of a task (only `await` runs one)".into());
                }
                if inlined(c) {
                    return Err("an inlined proc".into());
                }
                if !live[i] {
                    return Err(crate::live_callables::UNCALLED.into());
                }
                frame(m, c, at, page, words, frame_symbol(i, &c.name), false)
            })
            .collect();
    // The effect player's state, a static frame of its own that every
    // tick keeps (effects.rs).
    let voices = crate::voices::any(m).then_some(crate::voices::WORD);
    // `loading`, which the runtime keeps in a program with a seamless
    // goto (seamless.rs).
    let loading = crate::seamless::any(m)
        .then_some([crate::seamless::LOADING, crate::seamless::STATE])
        .into_iter()
        .flatten();
    // The tilesets scoped to scenes keep their load and stream state in a
    // word (ldh-gb tile_scopes.asm).
    let scoped = crate::maps::scoped(m).then_some(crate::maps::TILES);
    if crate::effects::any_tone(m.p)
        || voices.is_some()
        || crate::seamless::any(m)
        || scoped.is_some()
    {
        let tones = crate::effects::any_tone(m.p).then_some(crate::effects::WORDS);
        for (name, bytes) in tones
            .into_iter()
            .flatten()
            .chain(voices)
            .chain(loading)
            .chain(scoped)
        {
            let address = crate::statics::place(at, bytes, page);
            words.push(Symbol {
                name: name.to_owned(),
                address,
                bytes,
            });
        }
    }
    frames
}

/// The path of `await`s that reaches a task's call site: each `await`
/// statement's origin, outermost first.
pub(crate) type TaskPath = Vec<Origin>;

/// The deepest chain of `await`s given a frame: past it a site is
/// refused where it is lowered.
pub(crate) const TASK_DEPTH: usize = 16;

/// A frame for every task call site, by the `await`s that reach it from a
/// trail's code (each task's body lowered once per site, its own `await`s
/// sites below it), placed from `*at`.
pub(crate) fn task_frames(
    m: &Model<'_>,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
) -> HashMap<TaskPath, Result<Frame, String>> {
    let mut out = HashMap::new();
    let mut work: Vec<(TaskPath, &ast::Block)> = m
        .kind_trails
        .iter()
        .chain(&m.scene_trails)
        .flatten()
        .filter(|t| !t.is_branch())
        .map(|t| (Vec::new(), t.block))
        .collect();
    while let Some((path, block)) = work.pop() {
        let mut found = Vec::new();
        visit(block, &mut |s| {
            if let Some(call) = crate::tasks::awaited_task(s)
                && let ast::Callee::Task(id) = call.callee
            {
                found.push((s.origin, id));
            }
        });
        for (o, id) in found {
            let mut p = path.clone();
            p.push(o);
            // A shared pair's later sites are its first's (shares.rs).
            let p = m.canon.of(&p);
            if out.contains_key(&p) || p.len() > TASK_DEPTH {
                continue;
            }
            let c = &m.p.callables[id.index()];
            let name = format!("wTask{}_{}", out.len(), c.name);
            let f = frame(m, c, at, page, words, name, m.canon.is_shared(&p));
            out.insert(p.clone(), f);
            work.push((p, &c.body.block));
        }
    }
    out
}

/// The actor type a parameter of type `t` names, if it names one.
pub(crate) fn actor_ty(m: &Model<'_>, t: &ast::Type) -> Option<ActorTy> {
    match t {
        ast::Type::Kind(k) => m.kinds.iter().position(|x| x == k).map(ActorTy::Kind),
        ast::Type::Protocol(p) => Some(ActorTy::Protocol(*p)),
        _ => None,
    }
}

fn frame(
    m: &Model<'_>,
    c: &ast::CallableDecl,
    at: &mut u16,
    page: crate::statics::Pages,
    words: &mut Vec<Symbol>,
    name: String,
    shared: bool,
) -> Result<Frame, String> {
    // Offsets from the frame's start first; addresses once it is placed.
    let mut next: u16 = 0;
    let mut take = |bytes: u16| {
        let o = next;
        next += bytes;
        o
    };
    enum P {
        Value(u16, Vec<Leaf>),
        Ptr(u16, Vec<Leaf>, Option<ActorTy>, Option<u16>, Option<u16>),
    }
    let mut params = Vec::new();
    // A task's actor parameter where a spawn can replace its actor is its
    // address and generation, as an optional one is (recycle_refs.rs).
    let pointers = !crate::recycle_refs::actor_param_by_value(m.p, c);
    for p in &c.params {
        let array = crate::composite::array_of(&p.ty).is_some();
        let by_address = p.pass == Pass::Inout || is_composite(&p.ty) || array;
        params.push(match actor_ty(m, &p.ty).filter(|_| pointers) {
            Some(actor) => P::Ptr(take(2), Vec::new(), Some(actor), None, None),
            // A pool: its slot group's index (pool_params.rs); a `sfx`: its
            // sound's number (sfx_handles.rs).
            None if crate::pool_params::is_pool(&p.ty) || crate::sfx_handles::is_sfx(&p.ty) => {
                P::Value(take(1), crate::pool_params::leaves())
            }
            None => {
                let lv = leaves(m.p, &p.ty, m.refs).ok_or_else(|| {
                    let why = crate::naming::unlaid(m.p, &p.ty, m.refs);
                    format!("a call passing {why} (K1's frame)")
                })?;
                let cursor = array.then(|| take(2));
                if p.pass == Pass::Inout {
                    P::Ptr(take(2), lv, None, None, cursor)
                } else if by_address {
                    let at = take(2);
                    let scratch = take(size(&lv));
                    P::Ptr(at, lv, None, Some(scratch), cursor)
                } else {
                    let o = take(size(&lv));
                    P::Value(o, lv)
                }
            }
        });
    }
    let ret = match &c.returns {
        ast::Type::Unit => None,
        t => {
            let lv = leaves(m.p, t, m.refs).ok_or_else(|| {
                let why = crate::naming::unlaid(m.p, t, m.refs);
                format!("a call of a callable returning {why}")
            })?;
            Some((take(size(&lv)), lv))
        }
    };
    let locals: Vec<Option<(u16, Vec<Leaf>)>> = c
        .body
        .locals
        .iter()
        .map(|l| leaves(m.p, &l.ty, m.refs).map(|lv| (take(size(&lv)), lv)))
        .collect();
    let repeats = if c.kind == CallableKind::Task {
        crate::repeats::place_task(m.p, [&c.body.block], &mut next)
    } else {
        crate::repeats::Counters::new()
    };
    let back = shared.then(|| {
        let o = next;
        next += 1;
        o
    });
    let bytes = next.max(1);
    let base = crate::statics::place_whole(at, bytes, page)
        .ok_or_else(|| crate::statics::OVERRUN.to_owned())?;
    words.push(Symbol {
        name,
        address: base,
        bytes,
    });
    let slot = |o: u16, leaves: Vec<Leaf>| Slot {
        offset: base + o,
        leaves,
    };
    Ok(Frame {
        params: params
            .into_iter()
            .map(|p| match p {
                P::Value(o, lv) => Param::Value(slot(o, lv)),
                P::Ptr(o, leaves, actor, scratch, cursor) => Param::Ptr {
                    at: base + o,
                    cursor: cursor.map(|c| base + c),
                    scratch: scratch.map(|s| slot(s, leaves.clone())),
                    leaves,
                    actor,
                },
            })
            .collect(),
        locals: locals
            .into_iter()
            .map(|l| l.map(|(o, lv)| slot(o, lv)))
            .collect(),
        ret: ret.map(|(o, lv)| slot(o, lv)),
        repeats: repeats.shifted(base),
        back: back.map(|o| base + o),
        maps: Vec::new(),
    })
}
