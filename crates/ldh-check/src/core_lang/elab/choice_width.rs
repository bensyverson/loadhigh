//! D-CHOICE-TOO-WIDE and W-CHOICE-WIDTH (08 Revisions 1955 and 1957): a
//! menu item or a `dialog`'s choice drawn in the message box from column 1,
//! which runs past the box's last column, or whose hole leaves its width
//! unknown. Such a row has no ▼, so it may take the column a `say`'s ▼
//! does (issue Rty072). An item takes its cursor's cell and its glyphs; a
//! `dialog`'s choices share its last row, one blank cell between items
//! (question 495 (a); 04 §7 ▸ Fonts in text). A menu with `at (c, r)` is placed by its
//! writer, so its items are not judged, and a `targets` menu's names are
//! values the checker does not see.
//!
//! A scene's own draw is judged as the scene is typed (`forms.rs`,
//! `dialog_choice.rs`); a task's or an actor's is judged by each scene
//! that runs it, with that scene's box (`callee_rows.rs ▸
//! callee_draws`). A draw in a scene with no message box is not judged: a
//! menu there draws from the background's top left, 32 columns wide, and a
//! `dialog` stops the run before it draws.

use ldh_diag::Code;
use ldh_ir::ast::{Axis, Expr as Typed, ExprKind as TKind, Menu, MenuOption, MenuSource};
use ldh_ir::lir::{BOX_COLS, BOX_TEXT_COL};

use super::Elab;
use super::text_bounds::{glyph_width, text_origin};

/// The last column a menu or choice row draws: the box's last, which the
/// screen shows.
const LAST_COL: i64 = BOX_COLS as i64 - 1;

impl Elab<'_, '_> {
    /// D-CHOICE-TOO-WIDE or W-CHOICE-WIDTH for each item of `m`, which is
    /// drawn in a scene's message box unless `at` places it. A menu in a
    /// scene with no box draws from the background's top left, 32 columns
    /// wide, so it is not judged. Whether it was refused.
    pub(super) fn menu_widths(&mut self, m: &Menu) -> bool {
        let MenuSource::Items(items) = &m.source else {
            return false;
        };
        let boxed = self
            .scene_layer
            .as_ref()
            .is_some_and(|s| s.layer.messages.is_some());
        if !boxed || m.options.iter().any(|o| matches!(o, MenuOption::At { .. })) {
            return false;
        }
        if m.options
            .iter()
            .any(|o| matches!(o, MenuOption::Axis(Axis::Horizontal)))
        {
            self.row_widths("menu", items)
        } else {
            // One item a row, each from the box's column 1.
            items
                .iter()
                .any(|item| self.row_widths("menu", std::slice::from_ref(item)))
        }
    }

    /// D-CHOICE-TOO-WIDE or W-CHOICE-WIDTH for a `dialog`'s choice, whose
    /// items share the box's last row. A `dialog` in a scene with no box
    /// stops the run (`say.rs ▸ message_box`), so its width is moot.
    /// Whether it was refused.
    pub(super) fn dialog_choice_widths(&mut self, choice: &Typed) -> bool {
        let boxed = self
            .scene_layer
            .as_ref()
            .is_some_and(|s| s.layer.messages.is_some());
        if !boxed {
            return false;
        }
        if let TKind::Array(items) = &choice.kind {
            return self.row_widths("dialog choice", items);
        }
        false
    }

    /// The items of one box row, from column 1: each takes its cursor's
    /// cell, its glyphs, and a blank cell before the next. The first item
    /// whose last glyph lands past the box's last column is refused; an
    /// item whose width is unknown is warned of, and the row's later
    /// items' columns are not known. Whether it was refused.
    fn row_widths(&mut self, form: &str, items: &[Typed]) -> bool {
        let mut cursor = BOX_TEXT_COL;
        for item in items {
            let Some(width) = glyph_width(item) else {
                if matches!(item.kind, TKind::Template(_)) {
                    self.warn_choice_width(form, item);
                }
                return false;
            };
            let end = cursor + 1 + i64::from(width) - 1;
            if end > LAST_COL {
                self.refuse_choice_width(form, item, width, end);
                return true;
            }
            // The blank cell between this item and the next.
            cursor = end + 2;
        }
        false
    }

    /// D-CHOICE-TOO-WIDE at `item`, whose last glyph is column `end`.
    fn refuse_choice_width(&mut self, form: &str, item: &Typed, width: u32, end: i64) {
        let label = self.label(item);
        let (width, end, last) = (width.to_string(), end.to_string(), LAST_COL.to_string());
        let d = self.catalog(
            Code::ChoiceTooWide,
            text_origin(item),
            &[
                ("form", form),
                ("label", &label),
                ("width", &width),
                ("end", &end),
                ("last", &last),
            ],
        );
        self.report(d);
    }

    /// W-CHOICE-WIDTH at a template `item` whose hole leaves its width
    /// unknown.
    fn warn_choice_width(&mut self, form: &str, item: &Typed) {
        let label = self.label(item);
        let last = LAST_COL.to_string();
        let d = self.catalog(
            Code::ChoiceWidth,
            text_origin(item),
            &[("form", form), ("label", &label), ("last", &last)],
        );
        self.report(d);
    }

    /// An item as it is written, quoted: a literal's glyphs without its
    /// escapes left raw, a template's source.
    fn label(&self, item: &Typed) -> String {
        match &item.kind {
            TKind::Text(glyphs) => format!("\"{glyphs}\""),
            TKind::Convert { value, .. } => self.label(value),
            _ => self.text(item.origin).to_string(),
        }
    }
}
