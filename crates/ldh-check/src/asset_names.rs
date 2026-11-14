//! Names where a declaration of one kind is expected (rulings ▸ Forty-third
//! round 2, question 148): `play NAME` a sound, `music NAME` a song, `on hit
//! K` a kind or protocol, `test … in S` a scene, and each frame of an
//! `animtiles` a tile kind. A name that names nothing there is D-UNKNOWN-NAME
//! with the nearest names of the kind expected, not of every declaration.
//!
//! A name that resolves to something of another kind is D-TYPE-MISMATCH
//! against the asset type or kind expected (rulings ▸ Forty-sixth round 3,
//! question 191): `expected sfx in play, found song (tune)`, and so is a
//! local or field whose type is known and no sound; a test's scene is held
//! to a scene as a `goto`'s is.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Name, Node, StmtKind};
use ldh_syntax::{Parse, TokenKind};

use crate::check::Checker;
use crate::nearest::closest;
use crate::symbols::{Def, Symbols};
use crate::ty::{AssetKind, Ty};

impl<'a> Checker<'a, '_> {
    /// D-UNKNOWN-NAME for `name` with the nearest of the declarations
    /// `defs` admits.
    fn unknown_of(&mut self, name: Name<'a>, defs: impl Fn(Def) -> bool) {
        let syms = self.syms;
        let candidates = syms.defs.iter().filter(|(_, d)| defs(**d)).map(|(n, _)| *n);
        let nearest = closest(name.text, candidates).join(", ");
        self.report_unknown(name.text, &nearest, name.token.start, name.token.end());
    }

    /// `play NAME` and `music NAME`: NAME is a sound or a song, or a name in
    /// scope that may hold one (a handle is a value, 09 ▸ How the language
    /// references assets).
    pub(crate) fn sound_name(&mut self, kind: StmtKind, n: Node<'a>) {
        let Some(name) = n.words().nth(1) else {
            return;
        };
        if kind == StmtKind::Music && matches!(name.text, "stop" | "pause") {
            return;
        }
        let want = if kind == StmtKind::Play {
            AssetKind::Sfx
        } else {
            AssetKind::Song
        };
        if !self.name_exists(name.text) {
            self.unknown_of(name, |d| d == Def::Asset(want));
            return;
        }
        let Some(got) = self.named_kind(name.text) else {
            return;
        };
        if got != Ty::Asset(want).to_string() {
            let place = if kind == StmtKind::Play {
                "play"
            } else {
                "music"
            };
            let want = Ty::Asset(want).to_string();
            let remedy = format!("write a value of {want}, or change the declaration");
            self.wrong_kind(name, &want, place, &got, &remedy);
        }
    }

    /// What `name` names, as a mismatch's `found` reads it: its type where
    /// it is a value of a known type, else the word of its declaration;
    /// None where the type is not known.
    fn named_kind(&self, name: &str) -> Option<String> {
        let known = |t: Ty| (t != Ty::Unknown).then(|| t.to_string());
        if let Some(l) = self.local(name) {
            return known(l.ty.clone());
        }
        if let Some(t) = self
            .owner_field(name)
            .or_else(|| self.own_actor_field(name))
        {
            return known(t);
        }
        declared_kind(self.syms, name)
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

impl<'a> Checker<'a, '_> {
    /// D-TYPE-MISMATCH at `name`, which names `got` where `place` expects
    /// `want`.
    fn wrong_kind(&mut self, name: Name<'a>, want: &str, place: &str, got: &str, remedy: &str) {
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                name.token.start,
                name.token.end(),
                &[
                    ("want", want),
                    ("place", place),
                    ("got", got),
                    ("expr", name.text),
                ],
            )
            .with_remedy(remedy);
        self.out.diags.push(d);
    }

    /// `on hit K`, with or without `as`: K is a kind or a protocol.
    pub(crate) fn hit_kind(&mut self, words: &[Name<'a>]) {
        let [on, hit, kind, ..] = words else {
            return;
        };
        if on.text != "on" || hit.text != "hit" {
            return;
        }
        match self.syms.def(kind.text) {
            None => self.unknown_of(*kind, |d| matches!(d, Def::Kind | Def::Protocol)),
            Some(Def::Kind | Def::Protocol | Def::Imported) => {}
            Some(_) => {
                if let Some(got) = self.named_kind(kind.text) {
                    self.wrong_kind(
                        *kind,
                        "an actor kind or protocol",
                        "on hit",
                        &got,
                        "name an actor kind or a protocol",
                    );
                }
            }
        }
    }

    /// `test … in S`: S is a scene, as a `goto`'s is.
    pub(crate) fn test_scene(&mut self, scene: Option<Name<'a>>) {
        let Some(scene) = scene else {
            return;
        };
        if self.syms.def(scene.text) != Some(Def::Scene) {
            self.unknown_of(scene, |d| d == Def::Scene);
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
