//! Which message box's font a `say` or `dialog` types in: its scene's,
//! for a task's or an actor's every scene that runs it. A variable font's
//! box breaks lines by glyph widths, which neither the checker nor the
//! lints have, so both ask here before measuring a text at the fixed
//! font's advance.

use std::collections::HashSet;

use crate::ast::{
    AssetData, AssetDecl, CallableDecl, Expr, ExprKind, FontWidth, Origin, Program, SceneDecl,
    SceneId, SceneSetting, Span, Stmt, StmtKind, Wait,
};
use crate::reach::{Reach, expr_children, stmt_roots};
use crate::spawns::Spawns;

/// The width kind of the message box's font in a scene of `settings`:
/// the clause's, else the game font's, which takes a fixed one. None with
/// no box.
pub fn box_font(settings: &[SceneSetting], assets: &[AssetDecl]) -> Option<FontWidth> {
    settings.iter().find_map(|s| match *s {
        SceneSetting::Messages { font, .. } => {
            let kind = font.and_then(|f| match assets[f.index()].data {
                AssetData::Font { width } => Some(width),
                _ => None,
            });
            Some(kind.unwrap_or(FontWidth::Fixed))
        }
        _ => None,
    })
}

/// Where text `t` is written: the expression a conversion wraps.
pub fn text_origin(t: &Expr) -> Origin {
    match &t.kind {
        ExprKind::Convert { value, .. } => text_origin(value),
        _ => t.origin,
    }
}

/// Every statement scene `id` runs: its script's, field defaults' and
/// handlers', through every call, then those of each actor it can hold
/// whose kind `walked` does not yet mark. `reach` and `walked` may span
/// several scenes, so shared code is walked once for them all.
pub fn walk_scene(
    p: &Program,
    spawns: &Spawns,
    id: SceneId,
    reach: &mut Reach<'_, '_>,
    walked: &mut [bool],
    f: &mut dyn FnMut(&Stmt),
) {
    let s: &SceneDecl = &p.scenes[id.index()];
    reach.walk(&s.script.block, f);
    for d in s.fields.iter().filter_map(|x| x.default.as_ref()) {
        reach.walk_expr(d, f);
    }
    for h in &s.handlers {
        reach.walk(&h.body.block, f);
    }
    let mut kinds: Vec<_> = spawns.scene(id).iter().map(|h| h.kind).collect();
    kinds.sort();
    kinds.dedup();
    for k in kinds {
        if std::mem::replace(&mut walked[k.index()], true) {
            continue;
        }
        let k = &p.kinds[k.index()];
        reach.walk(&k.script.block, f);
        for d in k.fields.iter().filter_map(|x| x.decl.default.as_ref()) {
            reach.walk_expr(d, f);
        }
        for h in &k.handlers {
            reach.walk(&h.body.block, f);
        }
    }
}

/// Each `say` and `dialog` text, by file and span, that some variable
/// font's box runs and no fixed font's does. One that no scene runs, or
/// only scenes with no box, is not among them.
pub fn variable_only(p: &Program) -> HashSet<(u32, Span)> {
    let boxes: Vec<_> = (p.scenes.iter())
        .map(|s| box_font(&s.settings, &p.assets))
        .collect();
    if !boxes.contains(&Some(FontWidth::Variable)) {
        return HashSet::new();
    }
    let spawns = Spawns::new(p);
    let never = |_: &CallableDecl| false;
    let run_by = |width: FontWidth| {
        let mut texts = HashSet::new();
        let mut reach = Reach::new(p, &never);
        let mut walked = vec![false; p.kinds.len()];
        for (i, _) in boxes.iter().enumerate().filter(|(_, b)| **b == Some(width)) {
            let id = SceneId(i as u32);
            walk_scene(p, &spawns, id, &mut reach, &mut walked, &mut |st| {
                for t in typed_texts(st) {
                    let at = text_origin(t);
                    texts.insert((at.file.0, at.span));
                }
            });
        }
        texts
    };
    let mut only = run_by(FontWidth::Variable);
    for at in run_by(FontWidth::Fixed) {
        only.remove(&at);
    }
    only
}

/// The texts statement `s` types in a message box.
fn typed_texts(s: &Stmt) -> Vec<&Expr> {
    fn of<'a>(w: &'a Wait, out: &mut Vec<&'a Expr>) {
        if let Wait::Say { text, .. } | Wait::Dialog { text, .. } = w {
            out.push(text);
        }
    }
    let mut out = Vec::new();
    if let StmtKind::Await(w) = &s.kind {
        of(w, &mut out);
    }
    let mut exprs = stmt_roots(s);
    while let Some(e) = exprs.pop() {
        if let ExprKind::Await(w) = &e.kind {
            of(w, &mut out);
        }
        exprs.extend(expr_children(e));
    }
    out
}
