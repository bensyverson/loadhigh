//! The fixed layer shows only its declared rows (rulings ▸ Ninety-second
//! round 6, question 579 (b)): D-FIXED-ROW-UNDECLARED at a `text` or a
//! `menu` that draws on the fixed layer at a constant row outside every
//! row the scene declares (`FixedLayer::rows`: a top HUD's and its
//! overlay's, a bottom HUD's, the message box's), in the scene's own
//! script and handlers. A scene with no fixed layer declares no rows, so a
//! `text … on fixed` there never shows: it is refused at any row, constant
//! (leaf o3jjsG) or known only at run time (leaf sxXUCw, the row named as
//! written). A text of known width from a constant cell runs on from the
//! map's last column into the next row (question 451 (c)), and is judged
//! at every row it reaches, at the text, by its first glyph there. A draw
//! in a proc, a task or an actor is judged by each scene that runs it,
//! once every body is typed (callee_rows.rs). What the checker cannot see
//! (a row known at run time in a scene with rows, a `menu targets`, whose
//! items are counted as it opens) is the
//! interpreter's debug check `fixed_row_undeclared`, as D-TEXT-OUTSIDE-MAP
//! leaves its own. A `say` and a `dialog` type into the message box's
//! rows, which are declared, so neither is judged here.

use ldh_diag::Code;
use ldh_ir::ast::{Axis, Expr as Typed, Layer, Menu, MenuOption, MenuSource, Origin};

use super::text_bounds::{glyph_width, text_origin};
use super::{Elab, Reported};

/// What draws at the undeclared row.
enum Drawn {
    Text,
    /// A text's glyph `glyph` (1-based), the first it draws on a row past
    /// its first, `from`, running on from the map's last column.
    RunOn {
        glyph: i64,
        from: i64,
    },
    /// A menu's item (1-based, None for its first row) at its `at` row
    /// (`at`) or where it draws with none.
    Menu {
        item: Option<usize>,
        at: bool,
    },
}

impl<'a> Elab<'a, '_> {
    /// `text t at (x, y)` with layer `layer`, typed: refused when it
    /// draws on the fixed layer at a constant row the scene does not
    /// declare, its first or, of known width from a constant column, one it
    /// runs on into. D-TEXT-OUTSIDE-MAP has refused a text past the map.
    pub(super) fn text_fixed_row(
        &mut self,
        t: &Typed,
        x: &Typed,
        y: &Typed,
        layer: Option<Layer>,
    ) -> Result<(), Reported> {
        let Some(row) = self.constant_value(y) else {
            return self.no_rows_at_run_time(layer, y.origin);
        };
        self.fixed_row(row, layer, y.origin, Drawn::Text)?;
        let (Some(col), Some(n)) = (self.constant_value(x), glyph_width(t)) else {
            return Ok(());
        };
        let width = i64::from(
            crate::check_sources::DEFAULT_TARGET
                .profile()
                .maps
                .width_tiles,
        );
        if col < 0 || row < 0 || n == 0 {
            return Ok(());
        }
        let last = col + i64::from(n) - 1;
        for j in 1..=last / width {
            let glyph = j * width - col + 1;
            let drawn = Drawn::RunOn { glyph, from: row };
            self.fixed_row(row + j, layer, text_origin(t), drawn)?;
        }
        Ok(())
    }

    /// `menu [ … ]`, typed as `menu`, at `origin`: refused at its `at`
    /// row, or at the menu where it has none, when one of its items draws
    /// on the fixed layer at a constant row the scene does not declare. A
    /// menu's items run down from its first row an item a row, or along it
    /// with `axis horizontal`, from its `at`, else the message box's first
    /// row, else row 0 (crates/ldh-interp/src/menu.rs; question 497).
    pub(super) fn menu_fixed_rows(&mut self, menu: &Menu, origin: Origin) -> Result<(), Reported> {
        let MenuSource::Items(items) = &menu.source else {
            return Ok(());
        };
        let Some(scene) = &self.scene_layer else {
            return Ok(());
        };
        let mut first = (
            i64::from(scene.layer.messages.map_or(0, |(at, _)| at)),
            origin,
        );
        let mut across = false;
        let mut at = false;
        for o in &menu.options {
            match o {
                MenuOption::At { y, .. } => {
                    let Some(row) = self.constant_value(y) else {
                        return Ok(());
                    };
                    first = (row, y.origin);
                    at = true;
                }
                MenuOption::Axis(a) => across = *a == Axis::Horizontal,
                _ => {}
            }
        }
        let n = if across { 1 } else { items.len() };
        for i in 0..n {
            let row = first.0 + i64::try_from(i).unwrap_or(i64::MAX);
            let item = (i > 0).then_some(i + 1);
            self.fixed_row(row, None, first.1, Drawn::Menu { item, at })?;
        }
        Ok(())
    }

    /// A text on `layer` at a row known only at run time, written at
    /// `origin`: refused, naming the row as written, when it is on the
    /// fixed layer of a scene that declares no rows, where it never shows
    /// at any row (rulings ▸ Ninety-second round 6). In a scene with rows
    /// it is the debug check's.
    fn no_rows_at_run_time(
        &mut self,
        layer: Option<Layer>,
        origin: Origin,
    ) -> Result<(), Reported> {
        let Some(scene) = &self.scene_layer else {
            return Ok(());
        };
        let screen = &crate::check_sources::DEFAULT_TARGET.profile().screen;
        if layer.unwrap_or(scene.default) != Layer::Fixed || !scene.layer.rows(screen).is_empty() {
            return Ok(());
        }
        let name = scene.name.clone();
        let row = self.text(origin);
        Err(self.no_rows(row, &name, "text", origin))
    }

    /// D-FIXED-ROW-UNDECLARED at `origin` for `what` at `row`, as the
    /// message names it, on the fixed layer of scene `scene`, which
    /// declares no rows.
    fn no_rows(&mut self, row: &str, scene: &str, what: &str, origin: Origin) -> Reported {
        let d = self.catalog(
            Code::FixedRowUndeclared,
            origin,
            &[
                ("what", what),
                ("row", row),
                ("scene", scene),
                ("rows", "none: it has no hud or messages"),
                ("hud", "0"),
            ],
        );
        self.report(d.with_remedy(format!(
            "draw the text on bg, or give the scene a hud or messages that holds row {row}"
        )))
    }

    /// A draw on `layer` (None: the scene's default) at `row`, reported at
    /// `origin`: D-FIXED-ROW-UNDECLARED when it is on the fixed layer of a
    /// scene that has one and `row` is none of its declared rows.
    fn fixed_row(
        &mut self,
        row: i64,
        layer: Option<Layer>,
        origin: Origin,
        drawn: Drawn,
    ) -> Result<(), Reported> {
        let Some(scene) = &self.scene_layer else {
            return Ok(());
        };
        if layer.unwrap_or(scene.default) != Layer::Fixed {
            return Ok(());
        }
        let screen = &crate::check_sources::DEFAULT_TARGET.profile().screen;
        let rows = scene.layer.rows(screen);
        if u16::try_from(row).is_ok_and(|r| rows.contains(&r)) {
            return Ok(());
        }
        let hud = scene.layer.hud_top;
        let name = scene.name.clone();
        let what = match drawn {
            Drawn::Text => "text".to_owned(),
            Drawn::RunOn { glyph, .. } => format!("glyph {glyph} of the text"),
            Drawn::Menu { item: Some(i), .. } => format!("menu item {i}"),
            Drawn::Menu { item: None, .. } => "menu".to_owned(),
        };
        let (row_text, hud_text) = (row.to_string(), hud.to_string());
        // No fixed layer, no rows: only a text written `on fixed` gets here.
        if rows.is_empty() {
            return Err(self.no_rows(&row_text, &name, &what, origin));
        }
        let named = rows_named(&rows);
        let d = self.catalog(
            Code::FixedRowUndeclared,
            origin,
            &[
                ("what", &what),
                ("row", &row_text),
                ("scene", &name),
                ("rows", &named),
                ("hud", &hud_text),
            ],
        );
        // An overlay is a top HUD's, and holds rows on the screen only.
        let overlay = hud > 0 && row < i64::from(screen.height_tiles);
        let d = match (drawn, overlay) {
            (Drawn::Text | Drawn::RunOn { .. }, true) => self.overlaid(d, &name, origin, row),
            (Drawn::Text, false) => {
                d.with_remedy("move it into a declared row, or draw the text on bg")
            }
            (Drawn::RunOn { from, .. }, false) => d.with_remedy(format!(
                "shorten it, or move it left, to end in row {from}, or draw the text on bg"
            )),
            (Drawn::Menu { at, .. }, overlay) => {
                let mut r = if at {
                    "move it into a declared row with at".to_owned()
                } else {
                    "draw it in a declared row with at (x, y)".to_owned()
                };
                if overlay {
                    r.push_str(&format!(
                        ", or declare row {row} in the HUD's overlay, hud top {hud} overlay {row}"
                    ));
                }
                d.with_remedy(r)
            }
        };
        Err(self.report(d))
    }

    /// `d` with the suggestion that appends ` overlay ROW` to scene
    /// `scene`'s top HUD, where the draw at `origin` is the scene's own
    /// code and the HUD has no overlay yet (a second is D-HUD-OVERLAY's):
    /// the row then shows, over the map, so a suggestion (diagnostics
    /// audit ▸ Part 1). A draw in an actor or a callable is judged for
    /// every scene with its rows, so it takes none.
    fn overlaid(
        &self,
        d: ldh_diag::Diagnostic,
        scene: &str,
        origin: Origin,
        row: i64,
    ) -> ldh_diag::Diagnostic {
        let parse = &self.files[origin.file.0 as usize];
        let at = origin.span.start as usize;
        let Some(item) = parse.file().items().find(|i| {
            let (start, end) = ldh_syntax::ast::Node::new(i.syntax(), i.source_text()).range();
            i.kind == ldh_syntax::ast::ItemKind::Scene
                && i.name().is_some_and(|n| n.text == scene)
                && (start..end).contains(&at)
        }) else {
            return d;
        };
        let root = ldh_syntax::ast::Node::new(item.syntax(), item.source_text());
        let hud = root.node.descendants().into_iter().find(|n| {
            n.kind == ldh_syntax::NodeKind::HudDecl
                && ldh_syntax::ast::Node::new(n, item.source_text()).has_word("top")
        });
        let Some(hud) = hud.map(|n| ldh_syntax::ast::Node::new(n, item.source_text())) else {
            return d;
        };
        if hud.child(ldh_syntax::NodeKind::HudOverlay).is_some() {
            return d;
        }
        let end = hud.range().1;
        d.clone()
            .with_suggestion(parse.span(end, end), "", format!(" overlay {row}"))
            .unwrap_or(d)
    }
}

/// `rows` as a reader reads them: `row 0`, `rows 16 to 17`, `rows 0, 9 to
/// 10 and 16 to 17`.
fn rows_named(rows: &[u16]) -> String {
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for &r in rows {
        match runs.last_mut() {
            Some((_, end)) if *end + 1 == r => *end = r,
            _ => runs.push((r, r)),
        }
    }
    let named: Vec<String> = runs
        .iter()
        .map(|&(a, b)| {
            if a == b {
                a.to_string()
            } else {
                format!("{a} to {b}")
            }
        })
        .collect();
    let list = match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    let plural = rows.len() > 1;
    format!("{} {list}", if plural { "rows" } else { "row" })
}
