//! Which `proc`s and `fn`s some code can call, so that only they get a
//! static frame (frames.rs). A frame is WRAM below $D000 that the program
//! never gives back, so a module imported for one type (`use std.grid
//! { Cell }`, `use std.bigsprite { Big }`) used to cost every one of its
//! callables' frames, about 150 bytes for the two, though nothing called
//! them. The roots are every body and expression the lowering lowers
//! outside a callable: a kind's or scene's script and handlers, their
//! `when`s, their fields' defaults, a scene's settings, a `var`'s or
//! `let`'s start and a raster band's value; and `std.sound`'s three, which
//! the effect player calls with no call in the program (effects.rs). A
//! root this list misses makes a call of a callable with no frame, which
//! the lowering refuses where it is lowered ([`UNCALLED`]).

use ldh_ir::ast::{self, CallableId, SceneSetting, StmtKind};
use ldh_ir::reach::direct_callees;

use crate::model::Model;

/// Why a callable has no frame.
pub(crate) const UNCALLED: &str = "a call of a callable the live-callable scan missed";

/// A module's callables the sound player calls with no call in the
/// program (effects.rs, voices.rs).
const PLAYER_PREFIX: &str = "sound.";

/// An expression as a block's one statement, so the call graph's walk
/// reads its calls.
fn block_of(e: &ast::Expr) -> ast::Block {
    vec![ast::Stmt {
        origin: e.origin,
        kind: StmtKind::Return(Some(e.clone())),
    }]
}

/// Every body and expression outside a callable that the lowering lowers.
fn roots(p: &ast::Program) -> Vec<ast::Block> {
    let mut out: Vec<ast::Block> = Vec::new();
    let mut handlers = |hs: &[ast::Handler], script: &ast::Body| {
        out.push(script.block.clone());
        for h in hs {
            out.push(h.body.block.clone());
            out.extend(h.when.iter().map(block_of));
            if let ast::Trigger::When(e) = &h.trigger {
                out.push(block_of(e));
            }
        }
    };
    for k in &p.kinds {
        handlers(&k.handlers, &k.script);
    }
    for s in &p.scenes {
        handlers(&s.handlers, &s.script);
    }
    let defaults = p
        .kinds
        .iter()
        .flat_map(|k| k.fields.iter().map(|f| &f.decl))
        .chain(p.scenes.iter().flat_map(|s| &s.fields))
        .filter_map(|f| f.default.as_ref());
    out.extend(defaults.map(block_of));
    for s in &p.scenes {
        for setting in &s.settings {
            if let SceneSetting::Map(e) = setting {
                out.push(block_of(e));
            }
        }
    }
    out.extend(
        p.globals
            .iter()
            .filter_map(|g| g.value.as_ref())
            .map(block_of),
    );
    out.extend(
        p.rasters
            .iter()
            .flat_map(|r| &r.bands)
            .map(|b| block_of(&b.value)),
    );
    out
}

/// By callable: whether some code the lowering lowers can call it,
/// through any chain of calls.
pub(crate) fn reached(m: &Model<'_>) -> Vec<bool> {
    let p = m.p;
    let mut live = vec![false; p.callables.len()];
    let mut work: Vec<CallableId> = Vec::new();
    let enter = |ids: Vec<CallableId>, live: &mut Vec<bool>, work: &mut Vec<CallableId>| {
        for id in ids {
            if !std::mem::replace(&mut live[id.index()], true) {
                work.push(id);
            }
        }
    };
    for block in roots(p) {
        enter(direct_callees(p, &block), &mut live, &mut work);
    }
    let player: Vec<CallableId> = (0..p.callables.len())
        .filter(|&i| p.callables[i].name.starts_with(PLAYER_PREFIX))
        .map(|i| CallableId(i as u32))
        .collect();
    enter(player, &mut live, &mut work);
    while let Some(id) = work.pop() {
        let callees = direct_callees(p, &p.callables[id.index()].body.block);
        enter(callees, &mut live, &mut work);
    }
    live
}
