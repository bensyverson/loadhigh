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
use ldh_syntax::ast::{Item, Node};
use ldh_syntax::{NodeKind, TokenKind};

use crate::nearest::closest;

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

/// D-UNKNOWN-FRAME over `span` for `name`, which sprite `sprite` lacks,
/// where a look of kind `expected` stands, with the nearest of its looks
/// and, where one alone is nearest, that as the fix. Not yet naming the
/// item.
pub(crate) fn unknown_look(
    syms: &crate::symbols::Symbols<'_>,
    span: ldh_diag::Span,
    sprite: &str,
    expected: Expected,
    name: &str,
) -> Diagnostic {
    let nearest = syms
        .sprite_looks
        .get(sprite)
        .map(|looks| closest(name, looks.keys().copied()))
        .unwrap_or_default();
    let joined = nearest.join(", ");
    let mut args = vec![
        ("sprite", sprite),
        ("look", expected.word()),
        ("name", name),
    ];
    let d = if nearest.is_empty() {
        Diagnostic::from_catalog_also(Code::UnknownFrame, span.clone(), &args)
    } else {
        args.push(("nearest", joined.as_str()));
        Diagnostic::from_catalog(Code::UnknownFrame, span.clone(), &args)
    };
    let d = d.expect("08's templates for D-UNKNOWN-FRAME");
    // A suggestion, not a fix: the near miss may be another real name
    // whose look went away (rulings ▸ Hundred-twenty-first round 1).
    match nearest.as_slice() {
        [one] => d
            .with_suggestion(span, name, *one)
            .expect("D-UNKNOWN-FRAME is fixable with one nearest name"),
        _ => d,
    }
}

/// D-UNKNOWN-FRAME for each name in sprite `item`'s animations (`walk:
/// [walk1, walk2]`) that is none of its looks: a declaration check
/// (decl_checks.rs). Not yet naming the item.
pub(crate) fn anim_frames(
    syms: &crate::symbols::Symbols<'_>,
    parse: &ldh_syntax::Parse,
    item: &Item<'_>,
    sprite: &str,
) -> Vec<Diagnostic> {
    let node = Node::new(item.syntax(), item.source_text());
    let Some(anims) = node.child(NodeKind::Anims) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for def in anims.children().filter(|c| c.kind() == NodeKind::AnimDef) {
        let names = def
            .tokens()
            .skip_while(|t| t.kind != TokenKind::LBrack)
            .take_while(|t| t.kind != TokenKind::RBrack)
            .filter(|t| t.kind == TokenKind::Ident);
        for t in names {
            let text = t.text(node.source);
            if syms.sprite_look_of(sprite, text).is_none() {
                let span = parse.span(t.start, t.end());
                out.push(unknown_look(syms, span, sprite, Expected::Frame, text));
            }
        }
    }
    out
}
