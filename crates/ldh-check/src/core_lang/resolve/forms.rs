//! The names a statement form writes as words, not expressions, moved here
//! from the walk over the CST (question 428 (c); design part 12 ▸ Where
//! the checks no judge owns live), each with the walk's wording and kept
//! whatever else is reported: a played name nothing declares (`play bilp`,
//! D-UNKNOWN-NAME with the nearest sounds or songs; asset_names.rs), a
//! `goto`'s scene that names no scene (D-UNKNOWN-NAME), and `anim NAME`
//! of an animation the actor's sprite lacks (D-UNKNOWN-FRAME; looks.rs).

use ldh_diag::Diagnostic;
use ldh_syntax::ast::{Node, StmtKind};

use super::super::scope::OwnerCtx;
use super::super::stmt::{played_name, played_origin};
use super::super::tree::Ident;
use super::{Res, Resolver, Takes};
use crate::symbols::Def;

impl<'a> Resolver<'a, '_> {
    /// The words of form `node` that name something.
    pub(super) fn form_words(&mut self, node: Node<'a>) {
        if let Some(name) = played_name(node) {
            let res = self.value_res(name.text);
            if res == Res::Unknown {
                self.unknown_played(node, name);
            } else {
                self.record(name.text, played_origin(self.file, name), res);
            }
        }
        match StmtKind::of(node.kind()) {
            Some(StmtKind::Goto) => self.goto_scene(node),
            Some(StmtKind::Anim) => self.anim_look(node),
            _ => {}
        }
    }

    /// D-UNKNOWN-NAME at played `name`, which names nothing, with the
    /// nearest sounds (`play`) or songs (`music`).
    fn unknown_played(&mut self, node: Node<'a>, name: Ident<'a>) {
        let Some(kind) = StmtKind::of(node.kind()) else {
            return;
        };
        let want = crate::asset_names::played_def(kind);
        let at = (name.span.start as usize, name.span.end as usize);
        let d =
            crate::asset_names::unknown_among(self.syms, self.parse, name.text, at, |d| d == want);
        self.keep_at(name.span.start, d);
    }

    /// D-UNKNOWN-NAME at a `goto`'s scene that names no scene, with the
    /// nearest declared and local names.
    fn goto_scene(&mut self, node: Node<'a>) {
        let Some(scene) = node.words().nth(1).map(Ident::of) else {
            return;
        };
        if self.syms.def(scene.text) == Some(Def::Scene) {
            return;
        }
        let d = self.unknown_diagnostic(scene.text, scene.span, Takes::Scene);
        self.keep_at(scene.span.start, d);
    }

    /// D-UNKNOWN-FRAME at `NAME` of `anim NAME`, `node`, in an actor drawn
    /// with a sprite, where NAME is none of its animations and names
    /// nothing in scope (question 134).
    fn anim_look(&mut self, node: Node<'a>) {
        let Some(name) = node.words().nth(1) else {
            return;
        };
        let OwnerCtx::Actor(actor) = self.owner else {
            return;
        };
        let Some(sprite) = self.syms.kinds.get(actor).and_then(|k| k.sprite) else {
            return;
        };
        if name.text == "none" || self.value_res(name.text) != Res::Unknown {
            return;
        }
        let span = self.parse.span(name.token.start, name.token.end());
        let d = crate::looks::unknown_look(
            self.syms,
            span,
            sprite,
            crate::looks::Expected::Anim,
            name.text,
        );
        self.keep_at(name.token.start as u32, d);
    }

    /// Reports `d`, at `start`, naming the item, kept whatever else is
    /// reported (owners.rs ▸ merge); once per position.
    fn keep_at(&mut self, start: u32, d: Diagnostic) {
        if !self.unknown_at.insert(start) {
            return;
        }
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.kept.push(d.clone());
        self.out.diags.push(d);
    }
}
