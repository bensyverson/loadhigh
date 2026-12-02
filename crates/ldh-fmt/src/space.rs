//! The spaces inside a line: one space between two tokens unless a rule
//! below says none. 08 names two rules (spaces around binary operators and
//! after commas); the rest write what the corpus writes in every program
//! (Revision 1050 lists them).

use ldh_syntax::{NodeKind, TokenKind};

use crate::flat::Tok;

/// Whether one space goes between `a` and the token after it on its line,
/// `b`. Where none goes, [`crate::lines`] has checked the two still lex
/// apart.
pub(crate) fn space_between(a: &Tok, b: &Tok) -> bool {
    use TokenKind as T;
    if matches!(a.kind, T::LParen | T::LBrack) {
        return false;
    }
    if matches!(b.kind, T::RParen | T::RBrack | T::Comma | T::Colon) {
        return false;
    }
    if a.kind == T::LBrace && b.kind == T::RBrace {
        return false;
    }
    if a.kind == T::QuestionDot || b.kind == T::QuestionDot {
        return false;
    }
    // A member's dot touches both sides; an implicit member's touches the
    // name after it. `is` takes either: `a is .Fire`, `a is Action.Fire`.
    if b.kind == T::Dot && b.parent == NodeKind::IsExpr {
        return a.kind == T::Ident && a.text == "is";
    }
    if a.kind == T::Dot || is_member_dot(b) {
        return false;
    }
    if b.kind == T::Question && b.parent == NodeKind::Type {
        return false;
    }
    if is_prefix_operator(a) {
        // `- -x`, not `--x`, which reads as a decrement.
        return a.kind == T::Minus && b.kind == T::Minus;
    }
    if is_range(a) || is_range(b) {
        return false;
    }
    // `ring<u8, 4>`: the brackets of a type's argument.
    if (a.kind == T::Lt && a.parent == NodeKind::Type)
        || (matches!(b.kind, T::Lt | T::Gt) && b.parent == NodeKind::Type)
    {
        return false;
    }
    if matches!(b.kind, T::LParen | T::LBrack) {
        return !opens_arguments(a, b);
    }
    true
}

/// A dot between a value and its member, or in a path: not an implicit
/// member's (`.up`), and not the one that starts a pattern (`.Pick(i)`).
fn is_member_dot(t: &Tok) -> bool {
    t.kind == TokenKind::Dot
        && t.parent != NodeKind::ImplicitMember
        && !(t.parent == NodeKind::Pattern && t.first)
}

/// A unary `-`, `!`, `~` or `&` (the last passes a place, `&field`).
fn is_prefix_operator(t: &Tok) -> bool {
    use TokenKind as T;
    matches!(t.kind, T::Minus | T::Bang | T::Tilde | T::Amp) && t.parent != NodeKind::BinExpr
}

fn is_range(t: &Tok) -> bool {
    matches!(
        t.kind,
        TokenKind::DotDot | TokenKind::DotDotEq | TokenKind::DotDotDot
    )
}

/// `b`, a `(` or `[`, opens the arguments or index of what `a` ends: a
/// call, a declaration's parameters, an index or an array type. A bracket
/// that starts its own node (a tuple, a parenthesized expression, a list)
/// does not, and nor does a declaration's list of names (`sprite s 8x8
/// (a, b)`) or a position (`at (1, 0)`).
fn opens_arguments(a: &Tok, b: &Tok) -> bool {
    use TokenKind as T;
    let callee = matches!(
        a.kind,
        T::Ident | T::RParen | T::RBrack | T::Gt | T::Question
    );
    callee && !b.first && !lists_after_a_space(b.parent)
}

/// The nodes whose bracketed lists follow a space: asset declarations'
/// frame and name lists, a position after `at`, a menu's options, an asm
/// routine's effects.
pub(crate) fn lists_after_a_space(kind: NodeKind) -> bool {
    use NodeKind as N;
    matches!(
        kind,
        N::Table
            | N::Palette
            | N::Animtiles
            | N::Animframes
            | N::Tiles
            | N::Sprite
            | N::SpriteOverride
            | N::SpritePart
            | N::PartShift
            | N::Anims
            | N::AnimDef
            | N::Actor
            | N::TextStmt
            | N::MenuOpt
            | N::MenuSrc
            | N::Effect
            | N::Prop
            | N::Tileprops
            | N::Tilepal
            | N::Font
            | N::Picture
            | N::Song
            | N::Sfx
            | N::SfxTone
    )
}
