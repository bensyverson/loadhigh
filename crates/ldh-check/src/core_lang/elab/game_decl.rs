//! The manifest `game` into the typed AST (07 ▸ the manifest; 05 ▸ Text
//! and font): `target:`, `edition:`, `rom:`, `sram:`, `save_slots:`,
//! `font:` and `title:`, each as the checker validated it (items.rs: D-UNKNOWN-TARGET,
//! D-SRAM-SIZE, D-ROM-LAYOUT, D-TITLE; save_slots.rs: D-SAVE-SLOTS). A setting no part designs (spike s4's `type_ticks`, gap
//! G33) or a value the typed field cannot hold is a gap.
//!
//! A game has one manifest (rulings ▸ Sixty-sixth round 1; 07 ▸ `--target
//! T`, Revision 29): each `game` after the program's first, in source order
//! (files in order, each top to bottom), whatever its name, is
//! D-MEMBER-TWICE at its keyword, naming the first's line; the first is the
//! program's, as check_sources.rs reads the first's target.

use ldh_diag::Code;
use ldh_ir::ast::{AssetKind, Game, Origin, Program, Span};
use ldh_syntax::ast::{Item, ItemKind, Node};
use ldh_target::RomLayout;

use super::super::stmt::Program as Core;
use super::{Decls, Elab, Reported};
use crate::check_sources::{DEFAULT_TARGET, field_names, field_value};

/// The editions of the language this toolchain builds (rulings ▸
/// Eighty-eighth round 2).
pub(crate) const EDITIONS: [u32; 1] = [1];

/// `d`, D-UNKNOWN-EDITION over `span` (holding `written`), with the
/// suggestion that writes the one edition built, while only one is: the
/// game's code may lean on its edition's rules, so the edit is the
/// author's to confirm.
pub(crate) fn only_edition(
    d: ldh_diag::Diagnostic,
    span: ldh_diag::Span,
    written: &str,
) -> ldh_diag::Diagnostic {
    match EDITIONS.as_slice() {
        [one] => d
            .clone()
            .with_suggestion(span, written, one.to_string())
            .unwrap_or(d),
        _ => d,
    }
}

/// Fills `prog.game` from manifest `item`, named `name`, unless an earlier
/// manifest filled it; the gap, if one.
pub(super) fn game(
    decls: &Decls<'_, '_>,
    item: &Item<'_>,
    origin: Origin,
    name: &str,
    prog: &mut Program,
) -> Option<String> {
    if prog.game.is_some() {
        return None;
    }
    let text = |field: &str| field_value(item, field).map(|v: Node<'_>| v.text().trim().to_owned());
    let int = |field: &str| -> Result<Option<u32>, String> {
        match text(field) {
            None => Ok(None),
            Some(t) => crate::expr::parse_int(&t)
                .and_then(|v| u32::try_from(v).ok())
                .map(Some)
                .ok_or_else(|| format!("a game {field} that is no count: {t}")),
        }
    };
    for f in field_names(item) {
        if !matches!(
            f.text,
            "target" | "edition" | "rom" | "sram" | "save_slots" | "font" | "title"
        ) {
            return Some(format!("a game setting no part designs: {}", f.text));
        }
    }
    let target = match text("target") {
        None => DEFAULT_TARGET,
        Some(t) => match t.parse() {
            Ok(t) => t,
            Err(_) => return Some(format!("a game target that is no target: {t}")),
        },
    };
    // The edition is typed with the items, a position (game_edition).
    let rom = match text("rom") {
        None => RomLayout::default(),
        Some(r) => match RomLayout::from_spelling(&r) {
            Some(l) => l,
            // D-ROM-LAYOUT (decl_items.rs ▸ game_rom).
            None => return Some(format!("a game rom that is no layout: {r}")),
        },
    };
    let sram = match int("sram") {
        Ok(s) => s,
        Err(why) => return Some(why),
    };
    // A count outside 1 to 255 is D-SAVE-SLOTS (save_slots.rs), so it is
    // left out here rather than a gap.
    let save_slots = int("save_slots")
        .ok()
        .flatten()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|&n| n > 0);
    let font = match text("font") {
        None => None,
        // A font naming nothing is D-UNKNOWN-NAME (manifest_fonts).
        Some(f) if decls.syms.def(&f).is_none() => None,
        Some(f) => match decls.asset(&f) {
            Some((a, AssetKind::Font)) => Some(a),
            _ => return Some(format!("a game font that is no font: {f}")),
        },
    };
    prog.game = Some(Game {
        name: name.to_owned(),
        origin,
        target,
        edition: None,
        rom,
        sram,
        save_slots,
        font,
        // A value that is no title is D-TITLE (title.rs), so it is left
        // out here.
        title: field_value(item, "title").and_then(|v| crate::title::read(v).ok()),
    });
    None
}

impl<'a> Elab<'a, '_> {
    /// The `edition:` of manifest `item`, `e`, into the program's game
    /// where `item` is its manifest: a position expecting an unsigned
    /// integer (part 12 Revision 49), so `(1)` is 1 and `-(1 + 1.5)` or
    /// `true` is D-TYPE-MISMATCH, where a manifest's text once had to read
    /// as an integer or the setting was dropped as a defect.
    pub(super) fn game_edition(
        &mut self,
        item: &super::super::stmt::Item<'a>,
        e: Option<&super::super::tree::Expr<'a>>,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        let first =
            |g: &Game| g.origin.file == item.origin.file && g.origin.span == item.origin.span;
        let (Some(e), true) = (e, prog.game.as_ref().is_some_and(first)) else {
            return Ok(());
        };
        let site = super::Site::named("game", "edition", e.origin.span);
        let v = self.checked(e, super::Want::Unsigned(site))?;
        // A typed top-level `let` is a constant too (review rv68a F8).
        let edition = self.constant_value(&v).and_then(|c| u32::try_from(c).ok());
        let Some(edition) = edition else {
            let t = self.text(e.origin).to_owned();
            return Err(self.gap(e.origin, format!("a game edition that is no constant: {t}")));
        };
        // D-UNKNOWN-EDITION, naming the editions this ldh builds, as
        // D-UNKNOWN-TARGET names the targets (question 427 (b)).
        if !EDITIONS.contains(&edition) {
            let name = prog.game.as_ref().map_or("", |g| g.name.as_str());
            let valid: Vec<String> = EDITIONS.iter().map(u32::to_string).collect();
            let d = self.catalog(
                Code::UnknownEdition,
                e.origin,
                &[
                    ("name", name),
                    ("edition", &edition.to_string()),
                    ("valid", &valid.join(", ")),
                ],
            );
            let span = self.span(e.origin.file.0, e.origin.span);
            let d = only_edition(d, span, self.text(e.origin));
            return Err(self.report(d));
        }
        if let Some(g) = prog.game.as_mut() {
            g.edition = Some(edition);
        }
        Ok(())
    }

    /// D-UNKNOWN-NAME at the `font:` of each `game` manifest that names
    /// nothing declared, as a `text` statement's font is (rulings ▸
    /// Sixty-fourth round 2).
    pub(super) fn manifest_fonts(&mut self) {
        let mut unknown = Vec::new();
        for (fi, f) in self.files.iter().enumerate() {
            for item in f.file().items().filter(|i| i.kind == ItemKind::Game) {
                let Some(v) = field_value(&item, "font") else {
                    continue;
                };
                let name = v.text().trim();
                if name.is_empty() || self.decls.syms.def(name).is_some() {
                    continue;
                }
                let lead = v.text().len() - v.text().trim_start().len();
                let start = (v.range().0 + lead) as u32;
                let span = Span {
                    start,
                    end: start + name.len() as u32,
                };
                unknown.push((fi as u32, span, name.to_owned()));
            }
        }
        for (fi, span, name) in unknown {
            let at = Origin::hidden(ldh_ir::ast::FileId(fi), span, ldh_ir::ast::Hidden::Implied);
            let d = self.catalog_also(Code::UnknownName, at, &[("name", &name)]);
            self.report(d);
        }
    }

    /// D-MEMBER-TWICE at the keyword of each `game` manifest of `core`
    /// after the first, naming the first's line.
    pub(super) fn second_manifests(&mut self, core: &Core<'_>) {
        let mut first: Option<ldh_diag::Span> = None;
        for (fi, items) in core.files.iter().enumerate() {
            for item in items.iter().filter(|i| i.kind == ItemKind::Game) {
                let here = self.span(fi as u32, self.keyword(fi, item.origin, item.name));
                let Some(there) = &first else {
                    first = Some(here);
                    continue;
                };
                let tail = format!(
                    "; it is declared at {}, and again here",
                    crate::imports::place(&here, there)
                );
                let mut d = ldh_diag::Diagnostic::from_catalog(
                    Code::MemberTwice,
                    here,
                    &[("member", "game"), ("owner", "the program")],
                )
                .expect("08's template for D-MEMBER-TWICE")
                .with_remedy("delete one: a game has one manifest");
                d.message.push_str(&tail);
                self.report(d);
            }
        }
    }

    /// The span of the `game` keyword of the manifest at `origin` in file
    /// `file`, named `name`: the last `game` before its name, so a doc
    /// comment that says "game" is passed over.
    fn keyword(
        &self,
        file: usize,
        origin: Origin,
        name: Option<super::super::tree::Ident<'_>>,
    ) -> Span {
        let src = self.files[file].source();
        let (start, end) = (origin.span.start, origin.span.end);
        let before = name.map_or(end, |n| n.span.start);
        src.get(start as usize..before as usize)
            .and_then(|s| s.rfind("game"))
            .map_or(origin.span, |at| {
                let at = start + at as u32;
                Span {
                    start: at,
                    end: at + 4,
                }
            })
    }
}
