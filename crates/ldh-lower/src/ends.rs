//! Where an actor can end before a place holding a reference to it does.
//! Where one can, a stored reference keeps its slot's generation beside
//! its address and reads `none` once the slot is freed (question 710 (a);
//! refs.rs; patterns.md Errata 61, correcting Errata 39 and 54), as the
//! interpreter's does (03 ▸ Actor references; 06 ▸ Pools). What that does
//! not reach is refused by name: a `var`'s reference across a scene change,
//! and an array of references.

use ldh_ir::ast::{self, StmtKind};

use crate::LowerError;
use crate::model::Model;
use crate::refs::RefForm;
use crate::statics::visit;

/// Whether any statement of the program's code satisfies `f`.
fn anywhere(p: &ast::Program, f: &dyn Fn(&StmtKind) -> bool) -> bool {
    let mut found = false;
    let mut see = |b: &ast::Block| visit(b, &mut |s| found |= f(&s.kind));
    for k in &p.kinds {
        for h in &k.handlers {
            see(&h.body.block);
        }
        see(&k.script.block);
    }
    for s in &p.scenes {
        for h in &s.handlers {
            see(&h.body.block);
        }
        see(&s.script.block);
    }
    for c in &p.callables {
        see(&c.body.block);
    }
    found
}

/// Whether an actor can end while its scene runs: a `kill` anywhere, a
/// `recycle` pool, whose spawn replaces its oldest member with no `kill`
/// (04 ▸ 3 ▸ Recycling pools; 03 ▸ Actor references, Revision 23), or a
/// scene's map with spawn points, whose despawn is a kill without a
/// `kill` (05 ▸ Spawn points in maps; points.rs).
pub(crate) fn actors_end(m: &Model<'_>) -> bool {
    let p = m.p;
    p.pools.iter().any(|x| x.recycle)
        || anywhere(p, &|s| matches!(s, StmtKind::Kill(_)))
        || crate::points::any(m)
}

/// Whether a scene can end, every actor with it: a `goto` anywhere.
fn scenes_end(p: &ast::Program) -> bool {
    anywhere(p, &|s| matches!(s, StmtKind::Goto { .. }))
}

/// Whether any place that outlives a tick can hold a reference to an
/// actor: a `var`, a scene or actor field (a ring's items included), or a
/// task's frame (a parameter other than an actor's pointer, which the
/// checker keeps from outliving its actor across a wait, or a local), or
/// a script's local live across a wait (trail_frames.rs). A `proc`'s or
/// `fn`'s frame and a script's other locals end within the tick.
pub(crate) fn stores_ref(p: &ast::Program) -> bool {
    p.globals.iter().any(|g| holds_ref(p, &g.ty))
        || p.scenes
            .iter()
            .any(|s| s.fields.iter().any(|f| holds_ref(p, &f.ty)))
        || p.kinds
            .iter()
            .any(|k| k.fields.iter().any(|f| holds_ref(p, &f.decl.ty)))
        || p.callables
            .iter()
            .filter(|c| c.kind == ast::CallableKind::Task)
            .any(|c| {
                c.params.iter().any(|x| {
                    !matches!(x.ty, ast::Type::Kind(_) | ast::Type::Protocol(_))
                        && holds_ref(p, &x.ty)
                }) || c.body.locals.iter().any(|l| holds_ref(p, &l.ty))
            })
        || crate::trail_frames::holds_ref_across(p)
}

/// Whether a value of type `t` holds a reference to an actor anywhere in
/// it: itself, or a leaf of a record, an array or a ring of it.
pub(crate) fn holds_ref(p: &ast::Program, t: &ast::Type) -> bool {
    holds_ref_at(p, t, 16, false)
}

/// Whether a value of type `t` holds an array of references anywhere.
fn holds_ref_array(p: &ast::Program, t: &ast::Type) -> bool {
    holds_ref_at(p, t, 16, true)
}

fn holds_ref_at(p: &ast::Program, t: &ast::Type, depth: u8, arrays_only: bool) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    match t {
        ast::Type::Array(t, _) if crate::refs::is_ref(t) => true,
        t if crate::refs::is_ref(t) => !arrays_only,
        ast::Type::Optional(t) | ast::Type::Array(t, _) | ast::Type::Ring(t, _) => {
            holds_ref_at(p, t, depth, arrays_only)
        }
        ast::Type::Record(r) => p.records[r.index()]
            .fields
            .iter()
            .any(|f| holds_ref_at(p, &f.ty, depth, arrays_only)),
        _ => false,
    }
}

/// Each `var`, scene field (a ring's items included) and actor's own
/// field the program keeps that holds a reference the lowering cannot
/// keep, refused by name before any layout (review rv131 F2; Errata 61).
pub(crate) fn refuse_stored_refs(m: &Model<'_>) -> Result<(), LowerError> {
    let p = m.p;
    let vars = m.vars.iter().map(|g| {
        let d = &p.globals[g.index()];
        (&d.ty, &d.origin, true)
    });
    let scenes = m.scenes.iter().flat_map(|s| {
        let fields = &p.scenes[s.index()].fields;
        fields.iter().map(|f| (&f.ty, &f.origin, false))
    });
    let kinds = m.kinds.iter().flat_map(|k| {
        let own = p.kinds[k.index()]
            .fields
            .iter()
            .filter(|f| f.root.is_none());
        own.map(|f| (&f.decl.ty, &f.decl.origin, false))
    });
    for (t, o, var) in vars.chain(scenes).chain(kinds) {
        if let Some(what) = stored_ref_refusal(m, t, var) {
            return Err(LowerError::Unsupported { what, at: m.at(o) });
        }
    }
    Ok(())
}

/// Why a reference in a place of type `t` (a `var` when `var`) is
/// refused, if it is.
fn stored_ref_refusal(m: &Model<'_>, t: &ast::Type, var: bool) -> Option<String> {
    let p = m.p;
    if m.refs == RefForm::Checked && holds_ref_array(p, t) {
        return Some(
            "an array of references to actors where an actor can end (its elements have no room for a generation; patterns.md Errata 61)".into(),
        );
    }
    // A `var` outlives its scene, and the next scene's slots are not the
    // old one's: every scene start empties a `var`'s references
    // ([`scene_clears`]), except where they sit in a ring, whose items
    // that code does not reach.
    (var && scenes_end(p) && holds_ref_ring(p, t, 16)).then(|| {
        "a ring of references to actors in a `var` where a `goto` can end its scene (its items are not emptied at the next scene's start; patterns.md Errata 161)".into()
    })
}

/// Whether a value of type `t` holds a ring of references anywhere.
fn holds_ref_ring(p: &ast::Program, t: &ast::Type, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    match t {
        ast::Type::Ring(t, _) => holds_ref(p, t),
        ast::Type::Optional(t) | ast::Type::Array(t, _) => holds_ref_ring(p, t, depth),
        ast::Type::Record(r) => p.records[r.index()]
            .fields
            .iter()
            .any(|f| holds_ref_ring(p, &f.ty, depth)),
        _ => false,
    }
}

/// Where each `var` keeps a reference to an actor (its address's first
/// byte), for every scene start to empty (lir::Program::scene_clears;
/// patterns.md Errata 161): the interpreter's references made in an
/// earlier scene read `none` (ldh-interp memory.rs ▸ resolve's epoch), and
/// the new scene may lay another actor, of any kind, in the old one's
/// slot with its generation started again. None where no `goto` can end
/// a scene.
pub(crate) fn scene_clears(m: &Model<'_>, statics: &crate::statics::Statics) -> Vec<u16> {
    let p = m.p;
    let mut out = Vec::new();
    if !scenes_end(p) {
        return out;
    }
    for &g in &m.vars {
        let d = &p.globals[g.index()];
        let Some(slot) = statics.vars.get(&g.0) else {
            continue;
        };
        let mut at = slot.offset;
        ref_offsets(m, &d.ty, &mut at, &mut out);
    }
    out
}

/// Appends the address of each reference in a value of type `t` laid out
/// from `*at` (composite.rs ▸ leaves' order), and moves past it.
fn ref_offsets(m: &Model<'_>, t: &ast::Type, at: &mut u16, out: &mut Vec<u16>) {
    let p = m.p;
    match t {
        t if crate::refs::is_ref(t) => {
            out.push(*at);
            *at += if m.refs == RefForm::Checked { 3 } else { 2 };
        }
        ast::Type::Record(r) => {
            for f in &p.records[r.index()].fields {
                ref_offsets(m, &f.ty, at, out);
            }
        }
        ast::Type::Array(elem, n) if holds_ref(p, elem) => {
            for _ in 0..*n {
                ref_offsets(m, elem, at, out);
            }
        }
        _ => {
            let bytes = crate::composite::leaves(p, t, m.refs)
                .and_then(|ls| ls.last().map(|l| l.rel + l.ty.bytes() as u16))
                .unwrap_or(0);
            *at += bytes;
        }
    }
}
