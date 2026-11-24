//! W-TEXT-NO-FONT (08; 05 ▸ Text and font; leaf LSaxRP): text drawn in the
//! game font where the game's manifest names none. ldh-std ships no glyphs
//! for a built-in font, so the ROM draws such text as blank cells; the
//! interpreter falls back on a program's one declared font, which the ROM
//! does not, so the two screens differ too. The warning stands once a
//! program, at the first statement in source order that draws in the game
//! font: a `text` with no `font` clause, a `center`, a `menu`, and, where
//! the program declares no font a message box could name, a `say` or
//! `dialog`.
//!
//! On the typed AST, which holds each statement's resolved form. A std
//! module's statements are a library's (their files follow the program's
//! own in the typed tree) and are not warned of.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{self, AssetKind, Builtin, Callee, ExprKind, StmtKind, Wait};

use crate::program::CheckedProgram;

/// A statement that draws in the game font: where it starts, and what
/// 08's message calls it.
struct Site {
    file: usize,
    start: usize,
    end: usize,
    what: &'static str,
}

/// W-TEXT-NO-FONT at the program's first statement that draws in the game
/// font, when its `game` names no `font:`; none otherwise.
pub(crate) fn check(program: &CheckedProgram<'_>, typed: &ast::Program) -> Vec<Diagnostic> {
    let Some(game) = &typed.game else {
        return Vec::new();
    };
    if game.font.is_some() {
        return Vec::new();
    }
    let files = program.files;
    let fonts: Vec<&str> = (typed.assets.iter())
        .filter(|a| a.kind == AssetKind::Font)
        .map(|a| a.name.as_str())
        .collect();
    let mut first: Option<Site> = None;
    let mut see = |origin: &ast::Origin, what: &'static str| {
        let file = origin.file.0 as usize;
        if file >= files.len() || origin.span.end == 0 {
            return;
        }
        let site = Site {
            file,
            start: origin.span.start as usize,
            end: origin.span.end as usize,
            what,
        };
        if first
            .as_ref()
            .is_none_or(|f| (site.file, site.start) < (f.file, f.start))
        {
            first = Some(site);
        }
    };
    // A message box can name a declared font, so a `say` is judged only
    // where there is none to name.
    let says = fonts.is_empty();
    let waits = |w: &Wait| match w {
        Wait::Menu(_) => Some("menu"),
        Wait::Say { .. } if says => Some("say"),
        Wait::Dialog { .. } if says => Some("dialog"),
        _ => None,
    };
    let bodies = typed
        .kinds
        .iter()
        .flat_map(|k| std::iter::once(&k.script).chain(k.handlers.iter().map(|h| &h.body)))
        .chain(
            typed
                .scenes
                .iter()
                .flat_map(|s| std::iter::once(&s.script).chain(s.handlers.iter().map(|h| &h.body))),
        )
        .chain(typed.callables.iter().map(|c| &c.body));
    for body in bodies {
        ldh_ir::reach::visit(&body.block, &mut |s| {
            match &s.kind {
                StmtKind::Text(t) if t.font.is_none() => see(&s.origin, "text"),
                StmtKind::Call(c) if c.callee == Callee::Builtin(Builtin::Center) => {
                    see(&s.origin, "center");
                }
                StmtKind::Await(w) => {
                    if let Some(what) = waits(w) {
                        see(&s.origin, what);
                    }
                }
                _ => {}
            }
            for root in ldh_ir::reach::stmt_roots(s) {
                let mut todo = vec![root];
                while let Some(e) = todo.pop() {
                    match &e.kind {
                        ExprKind::Call(c) if c.callee == Callee::Builtin(Builtin::Center) => {
                            see(&e.origin, "center");
                        }
                        ExprKind::Await(w) => {
                            if let Some(what) = waits(w) {
                                see(&e.origin, what);
                            }
                        }
                        _ => {}
                    }
                    todo.extend(ldh_ir::reach::expr_children(e));
                }
            }
        });
    }
    let Some(site) = first else {
        return Vec::new();
    };
    let at = files[site.file].span(site.start, site.end);
    let font = fonts.first().copied().unwrap_or("NAME");
    vec![
        Diagnostic::from_catalog(
            Code::TextNoFont,
            at,
            &[("what", site.what), ("game", &game.name), ("font", font)],
        )
        .expect("08's template, filled with its holes"),
    ]
}
