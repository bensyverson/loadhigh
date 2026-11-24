//! L-TEXT-ON-BG-SCROLLING (08 ▸ Lint catalog; rulings ▸ Twelfth round
//! 20): a text drawn on the background in a scene whose camera moves
//! scrolls away with the map.
//!
//! Reach: each `text … at` in a scene's own code (its script and
//! handlers) that draws on the background, by `on bg` or by the default a
//! scene with no `hud` or `messages` gives (04 §7). The scene's camera
//! moves when a camera write (`camera = …`, `camera.x += …`) is in its own
//! code, in the code of an actor it can hold (ldh-ir spawns.rs ▸
//! `Spawns::scene`), or in a callable any of that code calls (a std
//! module's included); the camera is (0, 0) at every scene start (04 §7),
//! so another scene's own code, and an actor it alone holds, do not
//! count. An actor's text is not judged: an actor may be live in several
//! scenes.
//!
//! The remedy names the declared fixed row nearest the text's row (the
//! first declared row when the row is not a literal), and is withheld in a
//! scene with no `hud` or `messages`, where a text on fixed never shows
//! (08 Revision 252).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    BuiltinValue, Call, CallableId, Callee, Expr, ExprKind, Layer, Name, Place, PlaceBase,
    SceneDecl, Stmt, StmtKind, Target, Wait, default_text_layer, fixed_layer,
};

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

/// A body's camera writes and the callables it calls.
#[derive(Default)]
struct Camera {
    moves: bool,
    calls: Vec<CallableId>,
}

impl Camera {
    fn call(&mut self, c: &Call) {
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee {
            self.calls.push(id);
        }
    }
}

impl<'a> Visit<'a> for Camera {
    fn write(&mut self, p: &'a Place) {
        if matches!(p.base, PlaceBase::Name(Name::Builtin(BuiltinValue::Camera))) {
            self.moves = true;
        }
    }

    fn enter(&mut self, s: &'a Stmt) {
        if let StmtKind::Call(c) | StmtKind::Await(Wait::Task(c)) = &s.kind {
            self.call(c);
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
            ExprKind::Await(w) => {
                if let Wait::Task(c) = &**w {
                    self.call(c);
                }
            }
            _ => {}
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

/// Which code can move the camera, over every body the program holds, a
/// std module's included.
struct Movers {
    /// By callable: whether it, or a callable it calls, writes the camera.
    callables: Vec<bool>,
    /// By kind: whether its code, or a callable it calls, does.
    kinds: Vec<bool>,
}

impl Movers {
    fn new(cx: &Ctx<'_>) -> Self {
        let t = cx.typed;
        let body = |b: &ldh_ir::ast::Block| {
            let mut cam = Camera::default();
            walk::block(b, &mut cam);
            cam
        };
        let own: Vec<Camera> = t.callables.iter().map(|c| body(&c.body.block)).collect();
        let mut callables: Vec<bool> = own.iter().map(|c| c.moves).collect();
        while let Some(i) = (0..own.len())
            .find(|&i| !callables[i] && own[i].calls.iter().any(|c| callables[c.0 as usize]))
        {
            callables[i] = true;
        }
        let kinds = t
            .kinds
            .iter()
            .map(|k| {
                let mut cams = vec![body(&k.script.block)];
                cams.extend(k.handlers.iter().map(|h| body(&h.body.block)));
                cams.iter()
                    .any(|c| c.moves || c.calls.iter().any(|id| callables[id.0 as usize]))
            })
            .collect();
        Movers { callables, kinds }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let movers = Movers::new(cx);
    let spawns = ldh_ir::spawns::Spawns::new(cx.typed);
    let target = cx.typed.game.as_ref().map_or(Target::Dmg, |g| g.target);
    let screen = &target.profile().screen;
    let units = walk::units(cx);
    let mut out = Vec::new();
    for (i, scene) in cx.typed.scenes.iter().enumerate() {
        let own = |u: &&walk::Unit<'_>| u.owner == Owner::Scene(ldh_ir::ast::SceneId(i as u32));
        let mut cam = Camera::default();
        let mut texts = Texts::default();
        for u in units.iter().filter(own) {
            walk::unit(u, &mut cam);
            walk::unit(u, &mut texts);
        }
        // The camera is (0, 0) at every scene start (04 §7), so another
        // scene's writes do not count: only those of an actor this scene
        // can hold, and of a callable its code or such an actor calls.
        let moves = cam.moves
            || cam.calls.iter().any(|c| movers.callables[c.0 as usize])
            || spawns
                .scene(ldh_ir::ast::SceneId(i as u32))
                .iter()
                .any(|sp| movers.kinds[sp.kind.index()]);
        if !moves {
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
        return Diagnostic { remedy: None, ..d };
    }
    // `on fixed` where the text's row is one the scene declares, which
    // then stays put as the camera moves (diagnostics audit ▸ Part 1);
    // in another row it would never show (D-FIXED-ROW-UNDECLARED).
    let declared = row.is_some_and(|r| u16::try_from(r).is_ok_and(|r| rows.contains(&r)));
    match bg_clause(cx.parse(s.origin), s.origin.span.start as usize) {
        Some((start, end)) if declared => {
            let span = cx.parse(s.origin).span(start, end);
            d.clone().with_suggestion(span, "bg", "fixed").unwrap_or(d)
        }
        _ => d,
    }
}

/// The `bg` of the `on bg` clause of the `text` statement starting at byte
/// `at` of `parse`, read from its tokens, so a string holding the words
/// is never taken for the clause.
fn bg_clause(parse: &ldh_syntax::Parse, at: usize) -> Option<(usize, usize)> {
    let source = parse.source();
    parse.file().items().find_map(|item| {
        let stmt = item.syntax().descendants().into_iter().find(|n| {
            n.kind == ldh_syntax::NodeKind::TextStmt
                && n.first_token().is_some_and(|t| t.start == at)
        })?;
        let toks: Vec<_> = stmt.significant_tokens().collect();
        toks.windows(2)
            .find(|w| {
                w.iter().all(|t| t.kind == ldh_syntax::TokenKind::Ident)
                    && w[0].text(source) == "on"
                    && w[1].text(source) == "bg"
            })
            .map(|w| (w[1].start, w[1].end()))
    })
}
