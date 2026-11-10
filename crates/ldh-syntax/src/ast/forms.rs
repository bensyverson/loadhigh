//! Typed views of places, patterns and written types.

use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

use super::Name;
use super::expr::{Expr, Pattern, Place, TypeRef};
use super::node::{Element, Node};

/// One step of a place after its base.
#[derive(Clone, Copy)]
pub enum PlaceSeg<'a> {
    Field(Name<'a>),
    Index(Expr<'a>),
}

impl<'a> Place<'a> {
    pub fn base(&self) -> Option<Name<'a>> {
        self.0.words().next()
    }

    pub fn segments(&self) -> Vec<PlaceSeg<'a>> {
        let mut out = Vec::new();
        let mut after_dot = false;
        let mut seen_base = false;
        for el in self.0.elements() {
            match el {
                Element::Token(t) if t.kind == TokenKind::Dot => after_dot = true,
                Element::Token(t) if t.kind == TokenKind::Ident => {
                    if after_dot {
                        out.push(PlaceSeg::Field(Name {
                            text: t.text(self.0.source),
                            token: t,
                        }));
                    }
                    seen_base = true;
                    after_dot = false;
                }
                Element::Node(n) if seen_base => {
                    if let Some(e) = Expr::cast(n) {
                        out.push(PlaceSeg::Index(e));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// What a pattern is.
#[derive(Clone)]
pub enum PatternShape<'a> {
    /// `_`.
    Wildcard,
    /// `true`, `false`, `none` or `back`.
    Keyword(Name<'a>),
    /// A number, string or character.
    Literal(Token),
    /// A name or a path, with sub-patterns when parenthesized: a binder, a
    /// variant `Heal(t)`, `Action.Run`.
    Path {
        path: Vec<Name<'a>>,
        subs: Option<Vec<Pattern<'a>>>,
    },
    /// `.Heal(t)`, `.down`: a variant or member of the matched value's type
    /// (rulings ▸ Twenty-fifth round 1).
    Member {
        name: Name<'a>,
        subs: Option<Vec<Pattern<'a>>>,
    },
    /// `(a, b)`.
    Tuple(Vec<Pattern<'a>>),
}

impl<'a> Pattern<'a> {
    pub fn shape(&self) -> PatternShape<'a> {
        let subs = || {
            self.0
                .children()
                .filter_map(Pattern::cast)
                .collect::<Vec<_>>()
        };
        if let Some(path) = self.0.child(NodeKind::Path) {
            return PatternShape::Path {
                path: path.words().collect(),
                subs: self.0.has_token(TokenKind::LParen).then(subs),
            };
        }
        match self.0.tokens().next() {
            Some(t) if t.kind == TokenKind::Dot => match self.0.words().next() {
                Some(name) => PatternShape::Member {
                    name,
                    subs: self.0.has_token(TokenKind::LParen).then(subs),
                },
                None => PatternShape::Wildcard,
            },
            Some(t) if t.kind == TokenKind::LParen => PatternShape::Tuple(subs()),
            Some(t) if t.kind == TokenKind::Ident => {
                let name = Name {
                    text: t.text(self.0.source),
                    token: t,
                };
                if name.text == "_" {
                    PatternShape::Wildcard
                } else {
                    PatternShape::Keyword(name)
                }
            }
            Some(t) => PatternShape::Literal(t),
            None => PatternShape::Wildcard,
        }
    }
}

/// What a written type is.
#[derive(Clone)]
pub enum TypeShape<'a> {
    /// A path, `u8`, `Hero?`, `foes.Index`, `level_tiles.Tile`.
    Named { path: Vec<Name<'a>>, optional: bool },
    /// A keyword type: `text`, `map`, `sprite`, `tiles`, `palette`, `sfx`,
    /// `song`, `picture`, `font`.
    Keyword(Name<'a>),
    /// `T[N]`; `len` is None when the length does not read as a number.
    Array { elem: TypeRef<'a>, len: Option<u32> },
    /// `ring<T, N>`.
    Ring { elem: TypeRef<'a>, len: Option<u32> },
    /// `pool Shot`: a pool of a kind, passed as a parameter (rulings ▸
    /// Twenty-eighth round 6); where it may stand is ldh-check's rule.
    Pool { path: Vec<Name<'a>> },
}

fn int_token(n: Node<'_>) -> Option<u32> {
    n.tokens()
        .find(|t| t.kind == TokenKind::Int)
        .and_then(|t| t.text(n.source).replace('_', "").parse().ok())
}

impl<'a> TypeRef<'a> {
    pub fn shape(&self) -> TypeShape<'a> {
        let n = self.0;
        if let Some(elem) = n.child(NodeKind::Type).map(TypeRef) {
            let len = int_token(n);
            return if n.has_word("ring") {
                TypeShape::Ring { elem, len }
            } else {
                TypeShape::Array { elem, len }
            };
        }
        if let Some(path) = n.child(NodeKind::Path) {
            if n.has_word("pool") {
                return TypeShape::Pool {
                    path: path.words().collect(),
                };
            }
            return TypeShape::Named {
                path: path.words().collect(),
                optional: n.has_token(TokenKind::Question),
            };
        }
        match n.words().next() {
            Some(w) => TypeShape::Keyword(w),
            None => TypeShape::Named {
                path: Vec::new(),
                optional: false,
            },
        }
    }
}
