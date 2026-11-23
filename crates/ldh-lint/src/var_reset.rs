//! L-VAR-RESET-IN-SCENE (08 ▸ Lint catalog): a top-level `var` that one
//! scene sets as it starts and alone uses is a scene field written the
//! long way, since a scene's fields start at their defaults each time it
//! does (04 §2 ▸ Owners).
//!
//! Reach: each `var` (not `saved`) in the program's own files that every
//! body using it, by a read or a write, belongs to one scene (its script
//! or its handlers), that the scene reads, and that the scene's script
//! assigns whole among its top-level statements before the first that
//! waits, with a value that does not read the var and after no statement
//! that does (else the value crosses runs, which a field would lose).
//! A use in a callable, an actor, a test, another scene, or a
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

/// Whether anything walked reads the global `global`.
struct ReadsGlobal {
    global: usize,
    found: bool,
}

impl<'a> Visit<'a> for ReadsGlobal {
    fn expr(&mut self, e: &'a Expr) {
        self.found |=
            matches!(e.kind, ExprKind::Name(Name::Global(g)) if g.0 as usize == self.global);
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
        // The first top-level assignment before the first wait is the
        // reset; a field would lose the value it carries between runs
        // when it reads the var or a statement before it does.
        let mut seen = ReadsGlobal {
            global: i,
            found: false,
        };
        let mut resets = false;
        for st in scene
            .script
            .block
            .iter()
            .take_while(|st| owned::first_wait_in(st).is_none())
        {
            if let ldh_ir::ast::StmtKind::Assign { place, value } = &st.kind
                && place.segs.is_empty()
                && matches!(place.base, PlaceBase::Name(Name::Global(h)) if h.0 as usize == i)
            {
                walk::expr(value, &mut seen);
                resets = !seen.found;
                break;
            }
            walk::stmt(st, &mut seen);
        }
        if resets {
            let d = cx.diag(
                Code::VarResetInScene,
                g.origin,
                &[("name", &g.name), ("scene", &scene.name)],
            );
            out.push(moved(cx, g, scene, d));
        }
    }
    out
}

/// `d` with the suggestion that moves var `g` into `scene` as a field: its
/// line deleted and `NAME: T = V` made the scene body's first line (08
/// rule 5's own example of a suggestion). Only for a var declared alone on
/// its line, comment-free, and a scene of the program's own files.
fn moved(
    cx: &Ctx<'_>,
    g: &ldh_ir::ast::GlobalDecl,
    scene: &ldh_ir::ast::SceneDecl,
    d: Diagnostic,
) -> Diagnostic {
    if !cx.own(scene.origin) {
        return d;
    }
    let vsrc = cx.parse(g.origin).source();
    let at = g.origin.span.start as usize;
    let from = vsrc[..at].rfind('\n').map_or(0, |i| i + 1);
    let to = vsrc[at..].find('\n').map_or(vsrc.len(), |i| at + i);
    let line = vsrc[from..to].trim();
    let Some(field) = line.strip_prefix("var ") else {
        return d;
    };
    if !field.starts_with(g.name.as_str()) || field.contains("//") || field.contains(';') {
        return d;
    }
    let (del_from, del_to) = ldh_check::insertion::removal(vsrc, from, to);
    let ssrc = cx.parse(scene.origin).source();
    let text = cx.text(scene.origin);
    let (Some(open), Some(close)) = (text.find('{'), text.rfind('}')) else {
        return d;
    };
    let base = scene.origin.span.start as usize;
    let (ins, field_line) = ldh_check::insertion::prepend(ssrc, base + open, base + close, field);
    d.clone()
        .with_suggestion(
            cx.parse(g.origin).span(del_from, del_to),
            &vsrc[del_from..del_to],
            "",
        )
        .and_then(|d| d.with_suggestion(cx.parse(scene.origin).span(ins, ins), "", field_line))
        .unwrap_or(d)
}
