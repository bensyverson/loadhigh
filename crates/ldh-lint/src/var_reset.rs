//! L-VAR-RESET-IN-SCENE (08 ▸ Lint catalog): a top-level `var` that one
//! scene sets as it starts and alone uses is a scene field written the
//! long way, since a scene's fields start at their defaults each time it
//! does (04 §2 ▸ Owners).
//!
//! Reach: each `var` (not `saved`) in the program's own files that every
//! body using it, by a read or a write, belongs to one scene (its script
//! or its handlers), that the scene reads, and that the scene's script
//! assigns whole among its top-level statements before the first that
//! waits. A use in a callable, an actor, a test, another scene, or a
//! declaration (a default or another top-level initializer) makes it not
//! the scene's alone, even where only that scene calls the callable.
//! One walk over every body; at the `var`'s declaration.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{Expr, ExprKind, Mutability, Name, Place, PlaceBase};

use crate::Ctx;
use crate::owned;
use crate::units::Owner;
use crate::walk::{self, Visit};

#[derive(Clone, Copy, PartialEq)]
enum Users {
    Nobody,
    One(Owner),
    Many,
}

/// Each global's users and whether any read it.
struct Uses {
    owner: Option<Owner>,
    users: Vec<Users>,
    read: Vec<bool>,
}

impl Uses {
    fn used(&mut self, g: usize) {
        let Some(u) = self.users.get_mut(g) else {
            return;
        };
        *u = match (*u, self.owner) {
            (Users::Nobody, Some(o)) => Users::One(o),
            (Users::One(p), Some(o)) if p == o => Users::One(o),
            _ => Users::Many,
        };
    }
}

impl<'a> Visit<'a> for Uses {
    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Name(Name::Global(g)) = e.kind {
            self.used(g.0 as usize);
            if let Some(r) = self.read.get_mut(g.0 as usize) {
                *r = true;
            }
        }
    }

    fn write(&mut self, p: &'a Place) {
        if let PlaceBase::Name(Name::Global(g)) = p.base {
            self.used(g.0 as usize);
        }
    }

    fn declaring(&mut self, _owner: Option<Owner>) {
        self.owner = None;
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let n = cx.typed.globals.len();
    let mut uses = Uses {
        owner: None,
        users: vec![Users::Nobody; n],
        read: vec![false; n],
    };
    for u in walk::units(cx) {
        uses.owner = Some(u.owner);
        walk::unit(&u, &mut uses);
    }
    walk::declarations(cx, &mut uses);
    let mut out = Vec::new();
    for (i, g) in cx.typed.globals.iter().enumerate() {
        let Users::One(Owner::Scene(s)) = uses.users[i] else {
            continue;
        };
        if g.mutability != Mutability::Var || g.saved || !uses.read[i] || !cx.own(g.origin) {
            continue;
        }
        let scene = &cx.typed.scenes[s.0 as usize];
        let resets = scene
            .script
            .block
            .iter()
            .take_while(|st| owned::first_wait_in(st).is_none())
            .any(|st| {
                matches!(&st.kind, ldh_ir::ast::StmtKind::Assign { place, .. }
                    if place.segs.is_empty()
                        && matches!(place.base, PlaceBase::Name(Name::Global(h)) if h.0 as usize == i))
            });
        if resets {
            out.push(cx.diag(
                Code::VarResetInScene,
                g.origin,
                &[("name", &g.name), ("scene", &scene.name)],
            ));
        }
    }
    out
}
