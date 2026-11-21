//! D-FONT-MISSING-GLYPH (08; 09 ▸ Fonts): a literal drawn in a declared
//! font that uses a glyph the font lacks, which both executors draw blank.
//! A font's glyphs are its converted art's (gbcli's `FontAsset`), which
//! only a host that converts the game's art holds, so this is a function
//! of the checked program and the converted fonts, called by the `ldh`
//! verbs that convert them; [`crate::check`] reads no asset (08 Revision
//! 1141).
//!
//! What is judged: the literal text of a `text` (its font clause's font,
//! else the game font), of a `say` and a `dialog` and its choices in a
//! scene's own script and handlers (the scene's message box's font, else
//! the game font), and of a `menu`'s items and a `center` (the game font);
//! a template's literal parts, never its holes. A font the host converted
//! no art for, and the built-in font, are not judged. One report per font
//! and glyph, at the first string, in source order, that uses it.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    self, AssetData, AssetId, Builtin, Callee, Expr, ExprKind, Glyph, MenuSource, Origin,
    SceneSetting, StmtKind, TemplatePart, Wait,
};
use ldh_ir::lir::FontArt;
use ldh_ir::reach::{expr_children, stmt_roots, visit};

use crate::Checked;

/// D-FONT-MISSING-GLYPH for each glyph a literal of the accepted program
/// `checked` draws in a declared font that `fonts`, the fonts its host
/// converted, lacks; none for a refused program.
pub fn missing_glyphs(checked: &Checked<'_>, fonts: &[FontArt]) -> Vec<Diagnostic> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    let mut walk = Walk {
        game: typed.game.as_ref().and_then(|g| g.font),
        found: Vec::new(),
    };
    for s in &typed.scenes {
        let box_font = s
            .settings
            .iter()
            .find_map(|x| match x {
                SceneSetting::Messages { font, .. } => Some(font.or(walk.game)),
                _ => None,
            })
            .unwrap_or(walk.game);
        walk.block(&s.script.block, Some(box_font));
        for h in &s.handlers {
            walk.block(&h.body.block, Some(box_font));
        }
    }
    for k in &typed.kinds {
        walk.block(&k.script.block, None);
        for h in &k.handlers {
            walk.block(&h.body.block, None);
        }
    }
    for c in &typed.callables {
        walk.block(&c.body.block, None);
    }
    report(checked, typed, fonts, walk.found)
}

/// A glyph a literal draws in a font, and where the literal is.
struct Drawn {
    font: AssetId,
    glyph: Glyph,
    at: Origin,
}

/// Where the message box's font is known: a scene's own body. Some(None)
/// is the built-in font.
type BoxFont = Option<Option<AssetId>>;

struct Walk {
    /// The game font, where the manifest names a declared one.
    game: Option<AssetId>,
    found: Vec<Drawn>,
}

impl Walk {
    /// Every literal `block` and its nested blocks draw.
    fn block(&mut self, block: &ast::Block, box_font: BoxFont) {
        visit(block, &mut |s| self.stmt(s, box_font));
    }

    fn stmt(&mut self, s: &ast::Stmt, box_font: BoxFont) {
        match &s.kind {
            StmtKind::Text(t) => self.literal(&t.text, t.font.or(self.game)),
            StmtKind::Await(w) => self.wait(w, box_font),
            StmtKind::Call(c) => self.call(c),
            _ => {}
        }
        let mut exprs = stmt_roots(s);
        while let Some(e) = exprs.pop() {
            match &e.kind {
                ExprKind::Await(w) => self.wait(w, box_font),
                ExprKind::Call(c) => self.call(c),
                _ => {}
            }
            exprs.extend(expr_children(e));
        }
    }

    fn wait(&mut self, w: &Wait, box_font: BoxFont) {
        match w {
            Wait::Say { text, .. } => {
                if let Some(f) = box_font {
                    self.literal(text, f);
                }
            }
            Wait::Dialog { text, choice } => {
                let Some(f) = box_font else { return };
                self.literal(text, f);
                if let Some(Expr {
                    kind: ExprKind::Array(items),
                    ..
                }) = choice
                {
                    items.iter().for_each(|i| self.literal(i, f));
                }
            }
            Wait::Menu(m) => {
                if let MenuSource::Items(items) = &m.source {
                    items.iter().for_each(|i| self.literal(i, self.game));
                }
            }
            Wait::Task(_) | Wait::Fade { .. } => {}
        }
    }

    fn call(&mut self, c: &ast::Call) {
        if let (Callee::Builtin(Builtin::Center), Some(ast::Arg::Value(text))) =
            (&c.callee, c.args.first())
        {
            self.literal(text, self.game);
        }
    }

    /// The glyphs literal `e` draws in `font`, where it is one.
    fn literal(&mut self, e: &Expr, font: Option<AssetId>) {
        let Some(font) = font else { return };
        let runs: Vec<&ast::Glyphs> = match &e.kind {
            ExprKind::Text(g) => vec![g],
            ExprKind::Template(parts) => parts
                .iter()
                .filter_map(|p| match p {
                    TemplatePart::Text(g) => Some(g),
                    TemplatePart::Hole { .. } => None,
                })
                .collect(),
            _ => return,
        };
        // A space needs no glyph (the interpreter's frame.rs ▸ has_glyph),
        // and a line break is none.
        let drawn = runs
            .into_iter()
            .flat_map(|g| g.0.iter())
            .filter(|g| !matches!(g, Glyph::Char(' ' | '\n')));
        for g in drawn {
            self.found.push(Drawn {
                font,
                glyph: g.clone(),
                at: e.origin,
            });
        }
    }
}

/// A glyph's key in the converted art: its character, or its name.
fn key(g: &Glyph) -> String {
    match g {
        Glyph::Char(c) => c.to_string(),
        Glyph::Named(n) => n.clone(),
    }
}

/// One diagnostic per font and glyph `found` that `fonts` lacks, at the
/// first literal in source order.
fn report(
    checked: &Checked<'_>,
    typed: &ast::Program,
    fonts: &[FontArt],
    mut found: Vec<Drawn>,
) -> Vec<Diagnostic> {
    let files = checked.program.files;
    // A std body's literal is no program file's (its file id is past
    // them), and `std` draws its own glyphs.
    found.retain(|d| (d.at.file.0 as usize) < files.len());
    found.sort_by_key(|d| (d.at.file.0, d.at.span.start));
    let keys: HashMap<&str, HashSet<&str>> = fonts
        .iter()
        .map(|f| {
            let keys = f.glyphs.iter().map(|g| g.key.as_str()).collect();
            (f.name.as_str(), keys)
        })
        .collect();
    let mut seen: HashSet<(AssetId, String)> = HashSet::new();
    let mut out = Vec::new();
    for d in found {
        let decl = &typed.assets[d.font.index()];
        if !matches!(decl.data, AssetData::Font { .. }) {
            continue;
        }
        let Some(has) = keys.get(decl.name.as_str()) else {
            continue;
        };
        let k = key(&d.glyph);
        if has.contains(k.as_str()) || !seen.insert((d.font, k)) {
            continue;
        }
        let span =
            files[d.at.file.0 as usize].span(d.at.span.start as usize, d.at.span.end as usize);
        let file = decl
            .path
            .clone()
            .unwrap_or_else(|| format!("assets/fonts/{}.yaff", decl.name));
        let font = decl.name.as_str();
        out.push(match &d.glyph {
            Glyph::Char(c) => Diagnostic::from_catalog(
                Code::FontMissingGlyph,
                span,
                &[
                    ("ch", &c.to_string()),
                    ("code_point", &format!("U+{:04X}", u32::from(*c))),
                    ("font", font),
                    ("file", &file),
                ],
            )
            .expect("08's template, filled with its holes"),
            Glyph::Named(n) => named(span, n, font, &file, has),
        });
    }
    out
}

/// 08's wording for a `\g{name}` the font has no glyph of, naming the
/// font's nearest names.
fn named(
    span: ldh_diag::Span,
    name: &str,
    font: &str,
    file: &str,
    has: &HashSet<&str>,
) -> Diagnostic {
    // A glyph's name is a key of more than one character.
    let names = has.iter().copied().filter(|k| k.chars().nth(1).is_some());
    let near = crate::nearest::closest(name, names);
    let mut message = format!("\\g{{{name}}} names no glyph in font {font}");
    if !near.is_empty() {
        message.push_str(&format!("; nearest: {}", near.join(", ")));
    }
    Diagnostic::new(Code::FontMissingGlyph, span, message).with_remedy(format!(
        "draw it in {file}, or add it with gbcli font import FILE.bdf --chars"
    ))
}
