//! Names where a declaration of one kind is expected (rulings ▸ Forty-third
//! round 2, question 148): `play NAME` a sound, `music NAME` a song, `on hit
//! K` a kind or protocol, `test … in S` a scene, and each frame of an
//! `animtiles` a tile kind. A name that names nothing there is D-UNKNOWN-NAME
//! with the nearest names of the kind expected, not of every declaration.
//!
//! A name that resolves to something of another kind is D-TYPE-MISMATCH
//! against the asset type or kind expected (rulings ▸ Forty-sixth round 3,
//! question 191): `expected sfx in play, found song (tune)`, and so is a
//! local or field whose type is known and no sound; the elaborator reports
//! it (elab/stmt_forms.rs ▸ played, elab/handlers.rs; design part 12
//! Revision 79). A test's scene is held to a scene as a `goto`'s is.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, ItemKind, Node, StmtKind};
use ldh_syntax::{Parse, TokenKind};

use crate::decl_checks::Decls;
use crate::nearest::closest;
use crate::symbols::{Def, Symbols};
use crate::ty::{AssetKind, Ty};

/// D-UNKNOWN-NAME for `name` in `parse`'s file with the nearest of the
/// declarations `defs` admits. Not yet naming the item.
pub(crate) fn unknown_among(
    syms: &Symbols<'_>,
    parse: &Parse,
    name: &str,
    (start, end): (usize, usize),
    defs: impl Fn(Def) -> bool,
) -> Diagnostic {
    let candidates = syms.defs.iter().filter(|(_, d)| defs(**d)).map(|(n, _)| *n);
    let nearest = closest(name, candidates).join(", ");
    crate::nearest::unknown_name(syms, parse, name, &nearest, (start, end))
}

/// What a `play` (`Def::Asset(Sfx)`) or `music` form's name must be.
pub(crate) fn played_def(kind: StmtKind) -> Def {
    if kind == StmtKind::Play {
        Def::Asset(AssetKind::Sfx)
    } else {
        Def::Asset(AssetKind::Song)
    }
}

/// What the top-level declaration `name` is, as a mismatch's `found` reads
/// it: a global's type where it is known, an asset's type, else the word
/// of its declaration (`proc`); None where it is not declared or its type
/// is not known.
pub(crate) fn declared_kind(syms: &Symbols<'_>, name: &str) -> Option<String> {
    let word = match syms.def(name)? {
        Def::Var | Def::Const => {
            let t = syms.global(name)?;
            return (*t != Ty::Unknown).then(|| t.to_string());
        }
        Def::Asset(k) => return Some(Ty::Asset(k).to_string()),
        Def::Fn => "fn",
        Def::Proc => "proc",
        Def::Task => "task",
        Def::Record => "record",
        Def::Union => "union",
        Def::Enum => "enum",
        Def::Protocol => "protocol",
        Def::Kind => "actor kind",
        Def::Scene => "scene",
        Def::Pool => "pool",
        Def::Table => "table",
        Def::Rng => "rng",
        Def::Raster => "raster",
        Def::Event => "event",
        Def::Module => "module",
        Def::Imported => return None,
    };
    Some(word.to_owned())
}

impl<'a> Decls<'a, '_> {
    /// `on hit K` in each handler of owner `item`, with or without `as`: K
    /// is a kind or a protocol; one of another kind is the elaborator's
    /// D-TYPE-MISMATCH (elab/handlers.rs). Each named as its handler.
    pub(crate) fn hit_kinds(&mut self, item: &Item<'a>) {
        let base = self.label.clone();
        for h in item.handlers() {
            let Some(t) = h.trigger() else { continue };
            let words = t.words();
            let [on, hit, kind, ..] = words.as_slice() else {
                continue;
            };
            if on.text != "on" || hit.text != "hit" || self.syms.def(kind.text).is_some() {
                continue;
            }
            let at = (kind.token.start, kind.token.end());
            let d = unknown_among(self.syms, self.parse, kind.text, at, |d| {
                matches!(d, Def::Kind | Def::Protocol)
            });
            self.label = format!("{base}, handler {}", t.0.text());
            self.push(d);
        }
        self.label = base;
    }

    /// `test … in S`: S is a scene, as a `goto`'s is.
    pub(crate) fn test_scene(&mut self, item: &Item<'a>) {
        let words = item.item_words();
        let Some(scene) = words
            .iter()
            .position(|w| w.text == "in")
            .and_then(|i| words.get(i + 1))
        else {
            return;
        };
        if self.syms.def(scene.text) != Some(Def::Scene) {
            let at = (scene.token.start, scene.token.end());
            let d = unknown_among(self.syms, self.parse, scene.text, at, |d| d == Def::Scene);
            self.push(d);
        }
    }
}

/// D-UNKNOWN-NAME for each frame of an `animtiles` that no tileset of the
/// program declares as a kind, with the nearest kinds.
pub(crate) fn animtiles(files: &[Parse]) -> Vec<Diagnostic> {
    let mut kinds: Vec<&str> = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Tiles) {
            let node = Node::new(item.syntax(), item.source_text());
            kinds.extend(
                node.tokens()
                    .skip_while(|t| t.kind != TokenKind::LParen)
                    .filter(|t| t.kind == TokenKind::Ident)
                    .map(|t| t.text(node.source)),
            );
        }
    }
    kinds.sort_unstable();
    kinds.dedup();
    let mut out = Vec::new();
    for parse in files {
        for item in parse
            .file()
            .items()
            .filter(|i| i.kind == ItemKind::Animtiles)
        {
            let label = format!("animtiles {}", item.name().map_or("", |n| n.text));
            for (_, frames) in item.frame_lists() {
                for f in frames {
                    if kinds.binary_search(&f.text).is_ok() {
                        continue;
                    }
                    let span = parse.span(f.token.start, f.token.end());
                    let nearest = closest(f.text, kinds.iter().copied()).join(", ");
                    let d = if nearest.is_empty() {
                        Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", f.text)])
                    } else {
                        Diagnostic::from_catalog(
                            Code::UnknownName,
                            span,
                            &[("name", f.text), ("nearest", &nearest)],
                        )
                    };
                    out.push(
                        d.expect("08's templates for D-UNKNOWN-NAME")
                            .with_item(label.clone()),
                    );
                }
            }
        }
    }
    out
}
