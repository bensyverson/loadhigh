//! Where an actor can end before a place holding a reference to it does.
//! A stored reference is its slot's address alone, with no generation
//! check (patterns.md Errata 39, as corrected by Errata 54; question 710),
//! so a reference read after its actor ended would read the slot's next
//! occupant, or a free slot, where the interpreter reads none (03 ▸ Actor
//! references; 06 ▸ Pools). The lowering refuses, by name, every place a
//! reference can outlive its actor in.

use ldh_ir::ast::{self, StmtKind};

use crate::LowerError;
use crate::model::Model;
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

/// Whether an actor can end while its scene runs: a `kill` anywhere, or a
/// `recycle` pool, whose spawn replaces its oldest member with no `kill`
/// (04 ▸ 3 ▸ Recycling pools; 03 ▸ Actor references, Revision 23).
/// Streaming despawns are refused elsewhere (scene_maps.rs).
pub(crate) fn actors_end(p: &ast::Program) -> bool {
    p.pools.iter().any(|x| x.recycle) || anywhere(p, &|s| matches!(s, StmtKind::Kill(_)))
}

/// Whether a scene can end, every actor with it: a `goto` anywhere.
fn scenes_end(p: &ast::Program) -> bool {
    anywhere(p, &|s| matches!(s, StmtKind::Goto { .. }))
}

/// Whether a value of type `t` holds a reference to an actor anywhere in
/// it: itself, or a leaf of a record, an array or a ring of it.
pub(crate) fn holds_ref(p: &ast::Program, t: &ast::Type) -> bool {
    holds_ref_at(p, t, 16)
}

fn holds_ref_at(p: &ast::Program, t: &ast::Type, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };
    match t {
        ast::Type::Kind(_) | ast::Type::Protocol(_) => true,
        ast::Type::Optional(t) | ast::Type::Array(t, _) | ast::Type::Ring(t, _) => {
            holds_ref_at(p, t, depth)
        }
        ast::Type::Record(r) => p.records[r.index()]
            .fields
            .iter()
            .any(|f| holds_ref_at(p, &f.ty, depth)),
        _ => false,
    }
}

/// Each `var`, scene field (a ring's items included) and actor's own
/// field the program keeps that holds a reference where its actor can end
/// first, refused by name before any layout (review rv131 F2).
pub(crate) fn refuse_stored_refs(m: &Model<'_>) -> Result<(), LowerError> {
    let p = m.p;
    let vars = m.vars.iter().map(|g| {
        let d = &p.globals[g.index()];
        (&d.ty, &d.origin, Stored::Var)
    });
    let scenes = m.scenes.iter().flat_map(|s| {
        let fields = &p.scenes[s.index()].fields;
        fields
            .iter()
            .map(|f| (&f.ty, &f.origin, Stored::SceneField))
    });
    let kinds = m.kinds.iter().flat_map(|k| {
        let own = p.kinds[k.index()]
            .fields
            .iter()
            .filter(|f| f.root.is_none());
        own.map(|f| (&f.decl.ty, &f.decl.origin, Stored::KindField))
    });
    for (t, o, place) in vars.chain(scenes).chain(kinds) {
        if let Some(what) = stored_ref_refusal(p, t, place) {
            return Err(LowerError::Unsupported { what, at: m.at(o) });
        }
    }
    Ok(())
}

/// A place that outlives a tick.
#[derive(Clone, Copy)]
enum Stored {
    Var,
    SceneField,
    KindField,
}

/// Why a reference in a place of type `t`, `place`, is refused: its actor
/// can end before the place does. A `var` outlives its scene too.
fn stored_ref_refusal(p: &ast::Program, t: &ast::Type, place: Stored) -> Option<String> {
    if !holds_ref(p, t) {
        return None;
    }
    let (what, ends) = match place {
        Stored::Var => ("a `var`", actors_end(p) || scenes_end(p)),
        Stored::SceneField => ("a scene field", actors_end(p)),
        Stored::KindField => ("an actor's field", actors_end(p)),
    };
    ends.then(|| {
        format!(
            "a reference to an actor kept in {what} where an actor can end (a `kill`, a `recycle` pool{}), which needs a generation check (question 710)",
            if matches!(place, Stored::Var) {
                ", a `goto`"
            } else {
                ""
            }
        )
    })
}
