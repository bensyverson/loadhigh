//! L-SHARED-CURSOR (08 ▸ Lint catalog; rpg/S:133): two menus whose
//! results are assigned to one field share it as their cursor, so the
//! second opens where the first was left.
//!
//! Reach: an assignment of a whole `await menu …` to a field, bare in its
//! owner (`choice = await menu …`) or named through its scene
//! (`Battle.choice = …`), in an actor's or a scene's code, a callable's
//! for a scene's field; at each assignment after the first to the same
//! field, naming the first's line. A menu's result kept in a local is not
//! a field, and is not judged.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Expr, ExprKind, FieldIx, KindId, Name, PlaceBase, SceneId, Stmt, StmtKind, Wait,
};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Kind(KindId, FieldIx),
    Scene(SceneId, FieldIx),
}

struct Menus<'a> {
    owner: Owner,
    found: Vec<(Field, &'a Stmt)>,
}

fn is_menu(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Await(w) => matches!(**w, Wait::Menu(_)),
        ExprKind::Convert { value, .. } => is_menu(value),
        _ => false,
    }
}

impl<'a> Visit<'a> for Menus<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        let StmtKind::Assign { place, value } = &s.kind else {
            return;
        };
        if !place.segs.is_empty() || !is_menu(value) {
            return;
        }
        let field = match (place.base.clone(), self.owner) {
            (PlaceBase::Name(Name::OwnerField(ix)), Owner::Kind(k)) => Field::Kind(k, ix),
            (PlaceBase::Name(Name::OwnerField(ix)), Owner::Scene(sc)) => Field::Scene(sc, ix),
            (PlaceBase::Name(Name::SceneField(sc, ix)), _) => Field::Scene(sc, ix),
            _ => return,
        };
        self.found.push((field, s));
    }
}

fn name<'a>(cx: &Ctx<'a>, f: Field) -> &'a str {
    match f {
        Field::Kind(k, ix) => &cx.typed.kinds[k.0 as usize].fields[ix.0 as usize].decl.name,
        Field::Scene(s, ix) => &cx.typed.scenes[s.0 as usize].fields[ix.0 as usize].name,
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut found: Vec<(Field, &Stmt, String)> = Vec::new();
    for u in walk::units(cx) {
        let mut menus = Menus {
            owner: u.owner,
            found: Vec::new(),
        };
        walk::unit(&u, &mut menus);
        for (f, s) in menus.found {
            found.push((f, s, u.label.clone()));
        }
    }
    found.sort_by_key(|(_, s, _)| (s.origin.file, s.origin.span.start));
    let mut first: HashMap<Field, u32> = HashMap::new();
    let mut out = Vec::new();
    for (f, s, label) in found {
        if !cx.own(s.origin) {
            continue;
        }
        let line = cx.line(s.origin);
        let Some(&a) = first.get(&f) else {
            first.insert(f, line);
            continue;
        };
        let (a, b) = (a.to_string(), line.to_string());
        out.push(
            cx.diag(
                Code::SharedCursor,
                s.origin,
                &[("a", &a), ("b", &b), ("field", name(cx, f))],
            )
            .with_item(label),
        );
    }
    out
}
