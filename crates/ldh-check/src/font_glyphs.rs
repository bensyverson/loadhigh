//! D-FONT-MISSING-GLYPH (08; 09 ▸ Fonts): a literal drawn in a declared
//! font that uses a glyph the font lacks, which both executors draw blank.
//! A font's glyphs are its converted art's (gbcli's `FontAsset`), which
//! only a host that converts the game's art holds, so this is a function
//! of the checked program and the converted fonts, called by the `ldh`
//! verbs that convert them; [`crate::check`] reads no asset (08 Revision
//! 1141).
//!
//! What is judged: every literal text a `text` (its font clause's font,
//! else the game font), a `say` and a `dialog` and its choices (the
//! message box's font of the scene that runs it, else the game font), a
//! `menu`'s items and a `center` (the game font) can draw: the literal
//! written there, or each a constant there can be (glyph_values.rs: a
//! `let`, an element of a constant array, every element at an index that
//! is no constant, a table's column, a field of a `let` array of records,
//! each value a `fn` call returns), and each argument a callable draws through its parameter, at the call
//! (08 Revisions 1221 and 1320). A say in a task, a proc or an actor
//! takes the box font of every scene that can run it: the scene's own
//! code reaches callables through every call and `await`, and the actors
//! it can hold (ldh-ir spawns.rs). Code no scene runs is judged with no
//! box, so its says are not. A template's literal parts are judged, never
//! its holes. A font the host converted no art for, and the built-in font,
//! are not judged. One report per font and glyph, at the first string, in
//! source order, that uses it.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    self, AssetData, AssetId, Expr, ExprKind, Glyph, Origin, SceneId, SceneSetting, TemplatePart,
};
use ldh_ir::lir::FontArt;
use ldh_ir::reach::{Reach, visit};
use ldh_ir::spawns::Spawns;

use crate::Checked;
use crate::glyph_values::{
    Drawn as In, ParamDraws, Returns, Site, choice_texts, param_draws, returns, sites, texts,
};

/// D-FONT-MISSING-GLYPH for each glyph a literal of the accepted program
/// `checked` draws in a declared font that `fonts`, the fonts its host
/// converted, lacks; none for a refused program.
pub fn missing_glyphs(checked: &Checked<'_>, fonts: &[FontArt]) -> Vec<Diagnostic> {
    let Some(typed) = checked.runnable() else {
        return Vec::new();
    };
    let game = typed.game.as_ref().and_then(|g| g.font);
    let params = param_draws(typed, game);
    let rets = returns(typed);
    let mut walk = Walk {
        p: typed,
        game,
        params: &params,
        rets: &rets,
        found: Vec::new(),
    };
    let spawns = Spawns::new(typed);
    let never = |_: &ast::CallableDecl| false;
    // By box font: the walk of the code the scenes with that box run, and
    // by kind whether it has walked the kind's code. A callable or a kind
    // is judged once per box font, not once per scene: a second scene
    // with the same box finds the same glyphs (rv171's 2000 scenes each
    // holding one actor once re-walked its code per scene: leaf `xskPjX`).
    let mut boxes: HashMap<Option<AssetId>, (Reach<'_, '_>, Vec<bool>)> = HashMap::new();
    for (i, s) in typed.scenes.iter().enumerate() {
        let box_font = s
            .settings
            .iter()
            .find_map(|x| match x {
                SceneSetting::Messages { font, .. } => Some(font.or(game)),
                _ => None,
            })
            .unwrap_or(game);
        let (reach, walked) = boxes
            .entry(box_font)
            .or_insert_with(|| (Reach::new(typed, &never), vec![false; typed.kinds.len()]));
        let mut judge = |st: &ast::Stmt| walk.stmt(st, Some(box_font));
        reach.walk(&s.script.block, &mut judge);
        for h in &s.handlers {
            reach.walk(&h.body.block, &mut judge);
        }
        let mut kinds: Vec<_> = spawns
            .scene(SceneId(i as u32))
            .iter()
            .map(|h| h.kind)
            .collect();
        kinds.sort();
        kinds.dedup();
        for k in kinds {
            if std::mem::replace(&mut walked[k.index()], true) {
                continue;
            }
            let k = &typed.kinds[k.index()];
            reach.walk(&k.script.block, &mut judge);
            for h in &k.handlers {
                reach.walk(&h.body.block, &mut judge);
            }
        }
    }
    // What no scene runs draws its texts and centers all the same, should
    // it run; it knows no box.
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

/// Where the message box's font is known: code a scene runs. Some(None)
/// is the built-in font.
type BoxFont = Option<Option<AssetId>>;

struct Walk<'p> {
    p: &'p ast::Program,
    /// The game font, where the manifest names a declared one.
    game: Option<AssetId>,
    /// The fonts each callable's text parameters are drawn in.
    params: &'p ParamDraws,
    /// The values each `fn` returns.
    rets: &'p Returns<'p>,
    found: Vec<Drawn>,
}

impl Walk<'_> {
    /// Every literal `block` and its nested blocks draw.
    fn block(&mut self, block: &ast::Block, box_font: BoxFont) {
        visit(block, &mut |s| self.stmt(s, box_font));
    }

    fn stmt(&mut self, s: &ast::Stmt, box_font: BoxFont) {
        let (p, game, params, rets) = (self.p, self.game, self.params, self.rets);
        let font = |d: In| match d {
            In::Font(f) => Some(f),
            In::Box => box_font,
        };
        let mut drawn: Vec<(&Expr, Option<AssetId>)> = Vec::new();
        sites(s, game, &mut |site| match site {
            Site::Draw(e, d) => {
                if let Some(f) = font(d) {
                    drawn.extend(texts(p, rets, e).into_iter().map(|t| (t, f)));
                }
            }
            Site::Choice(e) => {
                if let Some(f) = box_font {
                    drawn.extend(choice_texts(p, rets, e).into_iter().map(|t| (t, f)));
                }
            }
            Site::Arg(callee, j, e) => {
                for d in params.get(&(callee, j)).into_iter().flatten() {
                    if let Some(f) = font(*d) {
                        drawn.extend(texts(p, rets, e).into_iter().map(|t| (t, f)));
                    }
                }
            }
        });
        for (e, f) in drawn {
            self.literal(e, f);
        }
    }

    /// The glyphs literal `e` draws in `font`.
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
