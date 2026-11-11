//! A sprite's frames and animations as values typed by their sprite (03 ▸
//! Asset handles; rulings ▸ Forty-third round 1), and D-UNKNOWN-FRAME for a
//! frame or an animation a known sprite lacks (question 147).
//!
//! A frame of `hero` is a `frame of hero` and an animation an `animation of
//! hero`, types no annotation names. An actor's `frame` is a frame of its
//! kind's sprite; through a protocol, which names no sprite, it stays
//! untyped (05-kernel-racer ▸ It does not set `frame`), and so does every
//! `anim` field (open question 190). A sprite's `frames` is an array of its
//! frames (09 ▸ A sprite's frame list), as long as its frame count.
//!
//! A bare name inside an actor still resolves to a local, a field, a
//! built-in or a declaration before a frame (question 134); D-UNKNOWN-FRAME
//! is reported only for a name that resolves to nothing.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, Name, Node};
use ldh_syntax::{NodeKind, TokenKind};

use crate::builtins;
use crate::check::{Checker, Owner};
use crate::nearest::closest;
use crate::parts::Look;
use crate::ty::Ty;

/// The member of every sprite that is its frame list (09 ▸ A sprite's
/// frame list and a tileset are arrays of their names).
const FRAMES: &str = "frames";

/// What D-UNKNOWN-FRAME calls the name it did not find.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Expected {
    Frame,
    Anim,
    /// A qualified member, `hero.jmup`, checked wherever it stands.
    Either,
}

impl Expected {
    fn word(self) -> &'static str {
        match self {
            Expected::Frame => "frame",
            Expected::Anim => "animation",
            Expected::Either => "frame or animation",
        }
    }
}

/// The type of sprite `sprite`'s look `look`.
fn look_ty(sprite: &str, look: Look) -> Ty {
    match look {
        Look::Frame => Ty::Frame(sprite.to_owned()),
        Look::Anim => Ty::Anim(sprite.to_owned()),
    }
}

impl<'a> Checker<'a, '_> {
    /// The sprite the enclosing actor is drawn with.
    fn own_sprite(&self) -> Option<&'a str> {
        let Owner::Actor(k) = self.owner else {
            return None;
        };
        self.syms.kinds.get(k)?.sprite
    }

    /// The type of bare `name` where it is a look of the actor's sprite.
    pub(crate) fn own_look_type(&self, name: &str) -> Option<Ty> {
        let (sprite, look) = self.own_sprite_look_of(name)?;
        Some(look_ty(sprite, look))
    }

    /// A root `Actor` field `name` of an actor of kind `kind`: its `frame`
    /// is a frame of the kind's sprite; the rest as for every actor.
    pub(crate) fn kind_actor_field(&self, kind: &str, name: &str) -> Option<Ty> {
        let sprite = self.syms.kinds.get(kind).and_then(|k| k.sprite);
        match (name, sprite) {
            ("frame", Some(s)) => Some(Ty::Frame(s.to_owned())),
            // An optional animation of the sprite (rulings ▸ Forty-sixth
            // round 2, question 190): `h.anim = none` clears it.
            ("anim", Some(s)) => Some(Ty::Optional(Box::new(Ty::Anim(s.to_owned())))),
            _ => builtins::actor_field(name),
        }
    }

    /// The enclosing actor's own root `Actor` field `name`, read bare.
    pub(crate) fn own_actor_field(&self, name: &str) -> Option<Ty> {
        match self.owner {
            Owner::Actor(k) => self.kind_actor_field(k, name),
            _ => builtins::actor_field(name),
        }
    }

    /// `sprite.member` where the member is one of its looks or its frame
    /// list; None for anything else.
    pub(crate) fn sprite_look_member(&self, sprite: &str, member: &str) -> Option<Ty> {
        if let Some(look) = self.syms.sprite_look_of(sprite, member) {
            return Some(look_ty(sprite, look));
        }
        (member == FRAMES).then(|| {
            Ty::Array(
                Box::new(Ty::Frame(sprite.to_owned())),
                self.frame_count(sprite),
            )
        })
    }

    /// How many frames sprite `sprite` declares, the length of its frame
    /// list (rulings ▸ Forty-sixth round 10, question 193).
    fn frame_count(&self, sprite: &str) -> Option<u32> {
        let looks = self.syms.sprite_looks.get(sprite)?;
        let n = looks.values().filter(|l| **l == Look::Frame).count();
        u32::try_from(n).ok()
    }

    /// D-UNKNOWN-FRAME at bare `name` where `want`, the expected type, is a
    /// look of the actor's own sprite and `name` resolves to nothing. True
    /// when reported.
    pub(crate) fn unknown_bare_look(&mut self, name: Name<'a>, want: &Ty) -> bool {
        let (sprite, expected) = match want {
            Ty::Frame(s) => (s, Expected::Frame),
            Ty::Anim(s) => (s, Expected::Anim),
            _ => return false,
        };
        if self.own_sprite() != Some(sprite.as_str()) || self.name_exists(name.text) {
            return false;
        }
        let sprite = sprite.clone();
        self.report_unknown_look(&sprite, expected, name);
        true
    }

    /// D-UNKNOWN-FRAME for `name`, which sprite `sprite` lacks, with the
    /// nearest of its looks and, where one alone is nearest, that as the
    /// fix.
    pub(crate) fn report_unknown_look(&mut self, sprite: &str, expected: Expected, name: Name<'a>) {
        let syms = self.syms;
        let nearest = syms
            .sprite_looks
            .get(sprite)
            .map(|looks| closest(name.text, looks.keys().copied()))
            .unwrap_or_default();
        let (start, end) = (name.token.start, name.token.end());
        let span = self.parse.span(start, end);
        let joined = nearest.join(", ");
        let mut args = vec![
            ("sprite", sprite),
            ("look", expected.word()),
            ("name", name.text),
        ];
        let d = if nearest.is_empty() {
            Diagnostic::from_catalog_also(Code::UnknownFrame, span.clone(), &args)
        } else {
            args.push(("nearest", joined.as_str()));
            Diagnostic::from_catalog(Code::UnknownFrame, span.clone(), &args)
        };
        let mut d = d.expect("08's templates for D-UNKNOWN-FRAME");
        if let [one] = nearest.as_slice() {
            d = d
                .with_fix(span, name.text, *one)
                .expect("D-UNKNOWN-FRAME is fixable with one nearest name");
        }
        if !self.label.is_empty() {
            d = d.with_item(self.label.clone());
        }
        self.out.diags.push(d);
    }

    /// `anim NAME` in an actor drawn with a sprite: NAME is one of its
    /// animations, unless it names something in scope (question 134).
    pub(crate) fn anim_stmt(&mut self, n: Node<'a>) {
        let Some(name) = n.words().nth(1) else {
            return;
        };
        let Some(sprite) = self.own_sprite() else {
            return;
        };
        if name.text == "none"
            || self.name_declared(name.text)
            || self.syms.sprite_look_of(sprite, name.text).is_some()
        {
            return;
        }
        self.report_unknown_look(sprite, Expected::Anim, name);
    }

    /// Each name in sprite `item`'s animations (`walk: [walk1, walk2]`) is
    /// one of its looks.
    pub(crate) fn anim_frames(&mut self, item: &Item<'a>, sprite: &str) {
        let node = Node::new(item.syntax(), item.source_text());
        let Some(anims) = node.child(NodeKind::Anims) else {
            return;
        };
        let source = node.source;
        for def in anims.children().filter(|c| c.kind() == NodeKind::AnimDef) {
            let names: Vec<Name<'a>> = def
                .tokens()
                .skip_while(|t| t.kind != TokenKind::LBrack)
                .take_while(|t| t.kind != TokenKind::RBrack)
                .filter(|t| t.kind == TokenKind::Ident)
                .map(|t| Name {
                    text: t.text(source),
                    token: t,
                })
                .collect();
            for name in names {
                if self.syms.sprite_look_of(sprite, name.text).is_none() {
                    self.report_unknown_look(sprite, Expected::Frame, name);
                }
            }
        }
    }
}
