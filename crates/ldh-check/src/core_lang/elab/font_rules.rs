//! Which kind of font may draw where (04 §7 ▸ Fonts in text):
//! D-VARIABLE-FONT-FIXED-ONLY at a `text` in a variable font in a HUD's
//! rows, at a `text` template with holes in one, and at a `game` manifest
//! whose `font:` names one; D-SPEED-FIXED-FONT at a `speed` on a `text`
//! that draws in a fixed font. A `say` or a `dialog` types in the message
//! box's font at its speed in either kind, holes and all, so neither is
//! judged here.
//!
//! A HUD's rows are judged as fixed_rows.rs judges the fixed layer's: at a
//! constant row in the scene's own script and handlers. A text in a proc,
//! a task or an actor, or at a row known only at run time, is not judged
//! (08 Revision 1140).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind, Layer, Origin, Speed, TemplatePart};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use super::{Elab, Reported};
use crate::check_sources::field_value;

/// The font a `text` draws in, as these rules weigh it.
#[derive(Clone, Copy)]
enum Drawn<'a> {
    /// The built-in game font, which is fixed.
    BuiltIn,
    Fixed(&'a str),
    Variable(&'a str),
}

/// What a `text` statement is, for these rules: its statement as the
/// message names it, `text "LIVES" at (1, 16)`, and its parts.
pub(super) struct TextParts<'t, 'a> {
    pub node: Node<'a>,
    pub text: &'t Typed,
    pub x: &'t Typed,
    pub y: &'t Typed,
    pub layer: Option<Layer>,
    pub font: Option<&'a str>,
    pub speed: Option<&'t Speed>,
}

impl<'a> Elab<'a, '_> {
    /// D-SPEED-FIXED-FONT or D-VARIABLE-FONT-FIXED-ONLY at the `text`
    /// statement `t`, typed, when it draws in a font its form refuses.
    pub(super) fn text_font_rules(&mut self, t: &TextParts<'_, 'a>) -> Result<(), Reported> {
        let drawn = self.drawn_in(t.font);
        match drawn {
            // A clause-less text draws in the game font, which the manifest's
            // `font:` already refuses once; refusing each text too would
            // report one mistake many times.
            Drawn::Variable(_) if t.font.is_none() => Ok(()),
            Drawn::Variable(font) => {
                if let Some(hole) = first_hole(t.text) {
                    return Err(self.hole_in_variable_font(t, hole, font));
                }
                self.hud_rows(t, font)
            }
            Drawn::BuiltIn | Drawn::Fixed(_) => match t.speed {
                Some(speed) => Err(self.speed_fixed_font(t, speed, drawn)),
                None => Ok(()),
            },
        }
    }

    /// The font a `text` whose clause names `clause` draws in: the font it
    /// names, else the game font (05 ▸ Text and font).
    fn drawn_in(&self, clause: Option<&'a str>) -> Drawn<'a> {
        let Some(name) = clause.or_else(|| self.game_font()) else {
            return Drawn::BuiltIn;
        };
        if self.decls.syms.variable_fonts.contains(name) {
            Drawn::Variable(name)
        } else if self.decls.syms.fixed_fonts.contains(&name) {
            Drawn::Fixed(name)
        } else {
            // A manifest's `font:` naming no font is refused elsewhere
            // (D-UNKNOWN-NAME, or a gap); its texts draw in the built-in.
            Drawn::BuiltIn
        }
    }

    /// The font the program's manifest names with `font:`, its first
    /// `game` in source order (game_decl.rs), found once.
    fn game_font(&self) -> Option<&'a str> {
        let files = self.files;
        *self.game_font.get_or_init(|| {
            let game = files
                .iter()
                .find_map(|f| f.file().items().find(|i| i.kind == ItemKind::Game))?;
            let name = field_value(&game, "font")?.text().trim();
            (!name.is_empty()).then_some(name)
        })
    }

    /// `text "SCORE {score}" at (1, 0)`, as the statement is written.
    fn text_stmt_named(&self, t: &TextParts<'_, 'a>) -> String {
        format!(
            "text {} at ({}, {})",
            self.text(t.text.origin),
            self.text(t.x.origin),
            self.text(t.y.origin)
        )
    }

    /// The remedy's fixed font: the first the program declares, else a
    /// name to declare.
    fn fixed_font_to_name(&self) -> &'a str {
        self.decls
            .syms
            .fixed_fonts
            .first()
            .copied()
            .unwrap_or("NAME")
    }

    fn hole_in_variable_font(
        &mut self,
        t: &TextParts<'_, 'a>,
        hole: &Typed,
        font: &str,
    ) -> Reported {
        let stmt = format!("the hole {{{}}}", self.text(hole.origin));
        let place = self.text_stmt_named(t);
        let fixed = self.fixed_font_to_name();
        let d = self.catalog(
            Code::VariableFontFixedOnly,
            self.form_origin(t.node),
            &[
                ("stmt", &stmt),
                ("place", &place),
                (
                    "rule",
                    "a changed hole would redraw every tile the text touches",
                ),
                ("font", font),
                ("fixed", fixed),
            ],
        );
        let d = self.switched_font(d, t.text.origin.file.0, t.node, font);
        self.report(d)
    }

    /// `d` with the suggestion that names the program's one fixed font for
    /// variable font `font` in the `font` clause of `text` statement
    /// `node`, of file `file`: the text then draws in other glyphs, so a suggestion
    /// (diagnostics audit ▸ Part 1). None where the program declares no
    /// fixed font or several, which leave the choice to the author.
    fn switched_font(
        &self,
        d: ldh_diag::Diagnostic,
        file: u32,
        node: Node<'a>,
        font: &str,
    ) -> ldh_diag::Diagnostic {
        let [fixed] = self.decls.syms.fixed_fonts.as_slice() else {
            return d;
        };
        let words: Vec<_> = node.words().collect();
        let Some(name) = words
            .windows(2)
            .find(|w| w[0].text == "font" && w[1].text == font)
            .map(|w| w[1].token)
        else {
            return d;
        };
        let parse = &self.files[file as usize];
        d.clone()
            .with_suggestion(parse.span(name.start, name.end()), font, *fixed)
            .unwrap_or(d)
    }

    /// D-VARIABLE-FONT-FIXED-ONLY when `t`, in variable font `font`, draws
    /// on the fixed layer at a constant row of a HUD of the scene whose
    /// script or handler holds it.
    fn hud_rows(&mut self, t: &TextParts<'_, 'a>, font: &str) -> Result<(), Reported> {
        let Some(scene) = &self.scene_layer else {
            return Ok(());
        };
        if t.layer.unwrap_or(scene.default) != Layer::Fixed {
            return Ok(());
        }
        let Some(row) = self.constant_value(t.y) else {
            return Ok(());
        };
        let Some(place) = hud_place(&scene.layer, row) else {
            return Ok(());
        };
        let stmt = self.text_stmt_named(t);
        let fixed = self.fixed_font_to_name();
        let d = self.catalog(
            Code::VariableFontFixedOnly,
            self.form_origin(t.node),
            &[
                ("stmt", &stmt),
                ("place", &place),
                ("rule", "HUD text takes a fixed font"),
                ("font", font),
                ("fixed", fixed),
            ],
        );
        let d = self.switched_font(d, t.text.origin.file.0, t.node, font);
        Err(self.report(d))
    }

    /// D-SPEED-FIXED-FONT at `t`'s speed clause, `t` drawing in fixed font
    /// `drawn`.
    fn speed_fixed_font(
        &mut self,
        t: &TextParts<'_, 'a>,
        speed: &Speed,
        drawn: Drawn<'a>,
    ) -> Reported {
        let clause = t.node.child(NodeKind::Speed);
        let at = clause.map_or_else(|| self.form_origin(t.node), |c| self.form_origin(c));
        let written = match speed {
            Speed::Max => "max",
            Speed::Frames(n) => self.text(n.origin),
        };
        let stmt = self.text_stmt_named(t);
        let font = match drawn {
            Drawn::Fixed(f) | Drawn::Variable(f) => f,
            Drawn::BuiltIn => "",
        };
        let mut d = self.catalog(
            Code::SpeedFixedFont,
            at,
            &[("stmt", &stmt), ("speed", written), ("font", font)],
        );
        if let Drawn::BuiltIn = drawn {
            // The built-in font has no name to give "fixed font {font}".
            d.message = format!(
                "{stmt} has speed {written}, but it draws in the built-in game font, which is fixed and draws at once"
            );
        }
        // A fixed font draws at once whatever the speed, so deleting the
        // clause changes nothing (rulings ▸ Hundred-twenty-first round 2).
        if let Some(c) = clause {
            let (start, end) = c.range();
            d = crate::deletion::delete(d, &self.files[at.file.0 as usize], start, end);
        }
        self.report(d)
    }

    /// D-VARIABLE-FONT-FIXED-ONLY at the `font:` of each `game` manifest
    /// that names a variable font: `menu`, `center` and every `text` with
    /// no font clause draw in the game font, which takes a fixed one.
    pub(super) fn variable_game_fonts(&mut self) {
        let mut found = Vec::new();
        for (fi, f) in self.files.iter().enumerate() {
            for item in f.file().items().filter(|i| i.kind == ItemKind::Game) {
                let Some(v) = field_value(&item, "font") else {
                    continue;
                };
                let name = v.text().trim();
                if !self.decls.syms.variable_fonts.contains(name) {
                    continue;
                }
                let game = item.name().map_or("", |n| n.text);
                found.push((fi, v, name, game));
            }
        }
        let fixed = self.fixed_font_to_name();
        for (fi, v, name, game) in found {
            let lead = v.text().len() - v.text().trim_start().len();
            let start = (v.range().0 + lead) as u32;
            let span = ldh_ir::ast::Span {
                start,
                end: start + name.len() as u32,
            };
            let at = Origin::hidden(
                ldh_ir::ast::FileId(fi as u32),
                span,
                ldh_ir::ast::Hidden::Implied,
            );
            let d = self.catalog(
                Code::VariableFontFixedOnly,
                at,
                &[
                    ("stmt", &format!("font: {name}")),
                    ("place", &format!("game {game}")),
                    (
                        "rule",
                        "menu, center and every text with no font clause draw in the game font, which takes a fixed font",
                    ),
                    ("font", name),
                    ("fixed", fixed),
                ],
            );
            // The game font becomes the one fixed font, as at a text.
            let d = match self.decls.syms.fixed_fonts.as_slice() {
                [one] => self.suggesting(d, at, one),
                _ => d,
            };
            self.report(d);
        }
    }
}

/// The first hole of template `t`, if it is one.
fn first_hole(t: &Typed) -> Option<&Typed> {
    let ExprKind::Template(parts) = &t.kind else {
        return None;
    };
    parts.iter().find_map(|p| match p {
        TemplatePart::Hole { value, .. } => Some(value),
        TemplatePart::Text(_) => None,
    })
}

/// The HUD whose rows hold screen row `row` of a scene with fixed layer
/// `layer`, as the message names it: a top HUD's rows, a bottom one's, or
/// a top HUD's overlay rows (ldh-target's `FixedLayer::rows`).
fn hud_place(layer: &ldh_target::FixedLayer, row: i64) -> Option<String> {
    let screen = &crate::check_sources::DEFAULT_TARGET.profile().screen;
    let h = i64::from(screen.height_tiles);
    let (top, bottom) = (i64::from(layer.hud_top), i64::from(layer.hud_bottom));
    if row < 0 || row >= h {
        return None;
    }
    if row < top {
        return Some(format!("hud top {top}'s rows"));
    }
    if row >= h - bottom {
        return Some(format!("hud bottom {bottom}'s rows"));
    }
    match layer.overlay {
        Some((at, n))
            if top > 0 && (i64::from(at)..i64::from(at) + i64::from(n)).contains(&row) =>
        {
            Some(format!("the overlay rows of hud top {top}"))
        }
        _ => None,
    }
}
