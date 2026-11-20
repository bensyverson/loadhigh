//! L-TEXT-ON-BG-SCROLLING (08 ▸ Lint catalog; rulings ▸ Twelfth round
//! 20): a text drawn on the background in a scene whose camera moves
//! scrolls away with the map.
//!
//! Reach: each `text … at` in a scene's own code (its script and
//! handlers) that draws on the background, by `on bg` or by the default a
//! scene with no `hud` or `messages` gives (04 §7). The scene's camera
//! moves when a camera write (`camera = …`, `camera.x += …`) is in its own
//! code, or in any actor's or callable's (a std module's included), since
//! those may run in it; another scene's own code does not count. An
//! actor's text is not judged: an actor may be live in several scenes.
//!
//! The remedy names the declared fixed row nearest the text's row (the
//! first declared row when the row is not a literal), and is withheld in a
//! scene with no `hud` or `messages`, where a text on fixed never shows
//! (08 Revision 252).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    BuiltinValue, Layer, Name, Place, PlaceBase, SceneDecl, Stmt, StmtKind, Target,
    default_text_layer, fixed_layer,
};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

#[derive(Default)]
struct Camera {
    moves: bool,
}

impl<'a> Visit<'a> for Camera {
    fn write(&mut self, p: &'a Place) {
        if matches!(p.base, PlaceBase::Name(Name::Builtin(BuiltinValue::Camera))) {
            self.moves = true;
        }
    }
}

#[derive(Default)]
struct Texts<'a> {
    found: Vec<&'a Stmt>,
}

impl<'a> Visit<'a> for Texts<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        if matches!(s.kind, StmtKind::Text(_)) {
            self.found.push(s);
        }
    }
}

/// Whether code outside every scene's own bodies moves the camera.
fn moved_elsewhere(cx: &Ctx<'_>) -> bool {
    let mut cam = Camera::default();
    for k in &cx.typed.kinds {
        for h in &k.handlers {
            walk::block(&h.body.block, &mut cam);
        }
        walk::block(&k.script.block, &mut cam);
    }
    for c in &cx.typed.callables {
        walk::block(&c.body.block, &mut cam);
    }
    cam.moves
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let elsewhere = moved_elsewhere(cx);
    let target = cx.typed.game.as_ref().map_or(Target::Dmg, |g| g.target);
    let screen = &target.profile().screen;
    let units = walk::units(cx);
    let mut out = Vec::new();
    for (i, scene) in cx.typed.scenes.iter().enumerate() {
        let own = |u: &&walk::Unit<'_>| u.owner == Owner::Scene(ldh_ir::ast::SceneId(i as u32));
        let mut cam = Camera { moves: elsewhere };
        let mut texts = Texts::default();
        for u in units.iter().filter(own) {
            walk::unit(u, &mut cam);
            walk::unit(u, &mut texts);
        }
        if !cam.moves {
            continue;
        }
        let rows = fixed_layer(&scene.settings).rows(screen);
        for s in texts.found {
            let StmtKind::Text(t) = &s.kind else {
                continue;
            };
            let layer = t
                .layer
                .unwrap_or_else(|| default_text_layer(&scene.settings));
            if layer != Layer::Bg || !cx.own(s.origin) {
                continue;
            }
            out.push(diagnostic(cx, scene, s, &t.y, &rows));
        }
    }
    out
}

fn diagnostic(
    cx: &Ctx<'_>,
    scene: &SceneDecl,
    s: &Stmt,
    y: &ldh_ir::ast::Expr,
    rows: &[u16],
) -> Diagnostic {
    let text = cx.text(s.origin).trim();
    let stmt = text
        .split(" on bg")
        .next()
        .and_then(|t| t.split(" speed").next())
        .unwrap_or(text)
        .trim();
    let row = cx.text(y.origin).trim().parse::<i64>().ok();
    let nearest = match row {
        Some(r) => rows
            .iter()
            .min_by_key(|&&d| (i64::from(d) - r).abs())
            .copied(),
        None => rows.first().copied(),
    };
    let row_text = nearest.map(|r| r.to_string()).unwrap_or_default();
    let d = cx
        .diag(
            Code::TextOnBgScrolling,
            s.origin,
            &[("stmt", stmt), ("scene", &scene.name), ("row", &row_text)],
        )
        .with_item(format!("scene {}", scene.name));
    if nearest.is_none() {
        Diagnostic { remedy: None, ..d }
    } else {
        d
    }
}
