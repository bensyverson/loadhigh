//! Typed views of declarations: callables and their parameters, top-level
//! bindings, unions, records, protocols, enums, owners' fields and handlers.

use crate::syntax_kind::NodeKind;
use crate::token::TokenKind;

use super::expr::{Expr, TypeRef, exprs_of};
use super::node::{Element, Node, views};
use super::stmt::{Block, Stmt, stmts_of};
use super::{Item, ItemKind, Name};

views! {
    Param = Param;
    Variant = Variant;
    ProtoField = ProtoField;
    FieldDecl = Field;
    Handler = Handler;
    Trigger = Trigger;
    /// `sprites cycle keep Ship, Boss`, a scene setting (rulings ▸
    /// Thirty-first round).
    SpritesDecl = SpritesDecl;
    /// `voices pulse2, noise` or `voices all`, a scene setting (rulings ▸
    /// Thirty-fifth round 1).
    VoicesDecl = VoicesDecl;
    /// `raster road`, a scene setting naming a top-level band (rulings ▸
    /// Twenty-sixth round 2).
    RasterDecl = RasterDecl;
    /// `hud top 1` or `hud top 1 overlay 9`, a scene setting.
    HudDecl = HudDecl;
    /// `overlay 9` or `overlay 9..11`, the rows a top HUD's second window
    /// segment shows (rulings ▸ Eighty-ninth round 1, question 570).
    HudOverlay = HudOverlay;
    /// `messages rows 4 at row 14`, a scene setting.
    MessagesDecl = MessagesDecl;
    /// `tone E6 to A6 for 4`, an `sfx` declared inline (rulings ▸
    /// Ninety-fourth round 5, question 608).
    SfxTone = SfxTone;
    /// `shade #346856 darkgray`, a color pinned to a DMG shade (question
    /// 993).
    ShadePin = Shade;
    /// `canvas pad 128x96 saved`, a canvas (02 Revision 1541).
    CanvasDecl = Canvas;
}

impl<'a> SfxTone<'a> {
    /// The note it starts on, as written.
    pub fn from(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    /// The note it glides to, as written; None without `to`.
    pub fn to(&self) -> Option<Name<'a>> {
        let mut words = self.0.words().skip(2);
        words.next().filter(|w| w.text == "to")?;
        words.next()
    }

    /// Its length in ticks, as written.
    pub fn length(&self) -> Option<&'a str> {
        int_texts(self.0).next()
    }

    /// The length's token.
    pub fn length_token(&self) -> Option<crate::Token> {
        self.0.tokens().find(|t| t.kind == TokenKind::Int)
    }
}

impl<'a> MessagesDecl<'a> {
    /// The box's row count as written.
    pub fn rows(&self) -> Option<&'a str> {
        int_texts(self.0).next()
    }

    /// The box's first row as written.
    pub fn at_row(&self) -> Option<&'a str> {
        int_texts(self.0).nth(1)
    }
}

impl<'a> ShadePin<'a> {
    /// The pin as written: its color (`#f80` or `#ff8800`) and its shade's
    /// name. None where the item is malformed — no 3-or-6-digit hex color
    /// (the lexer takes 3 to 6 digits as one COLOR) or no word where the
    /// shade stands.
    pub fn written(&self) -> Option<(&'a str, Name<'a>)> {
        let t = self.color_token()?;
        let color = t.text(self.0.source);
        if !matches!(color.len() - 1, 3 | 6) {
            return None;
        }
        let shade = self
            .0
            .words()
            .nth(1)
            .filter(|w| !crate::keyword::is_reserved(w.text))?;
        Some((color, shade))
    }

    /// The color's token, for a diagnostic's span; None where the item is
    /// malformed.
    pub fn color_token(&self) -> Option<crate::Token> {
        self.0
            .tokens()
            .nth(1)
            .filter(|t| t.kind == TokenKind::Color)
    }
}

impl<'a> HudDecl<'a> {
    /// `top` or `bottom`; None when the setting is malformed.
    pub fn edge(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    /// The row count as written; None when the setting is malformed.
    pub fn rows(&self) -> Option<&'a str> {
        int_texts(self.0).next()
    }

    /// Its `overlay` clauses, in order; a second is ldh-check's refusal
    /// (D-HUD-OVERLAY).
    pub fn overlays(&self) -> impl Iterator<Item = HudOverlay<'a>> + 'a {
        self.0.children().filter_map(HudOverlay::cast)
    }
}

impl<'a> HudOverlay<'a> {
    /// The first row as written.
    pub fn first(&self) -> Option<&'a str> {
        int_texts(self.0).next()
    }

    /// The row after the last as written, `B` of `A..B`; None for one row.
    pub fn end(&self) -> Option<&'a str> {
        if !self.0.has_token(TokenKind::DotDot) {
            return None;
        }
        int_texts(self.0).nth(1)
    }
}

/// The texts of node `n`'s own integer tokens, in order.
fn int_texts<'a>(n: Node<'a>) -> impl Iterator<Item = &'a str> + 'a {
    n.tokens()
        .filter(|t| t.kind == TokenKind::Int)
        .map(move |t| t.text(n.source))
}

impl<'a> CanvasDecl<'a> {
    /// Its size as written, `128x96` (or `0x16`, which lexes as hex).
    pub fn size_token(&self) -> Option<crate::Token> {
        self.0
            .tokens()
            .find(|t| matches!(t.kind, TokenKind::Size | TokenKind::Hex))
    }

    /// Its size in pixels, width then height, where both sides read as
    /// numbers; their range is the checker's (D-CANVAS-SIZE).
    pub fn size(&self) -> Option<(u32, u32)> {
        let text = self.size_token()?.text(self.0.source);
        let (w, h) = text.split_once(['x', 'X'])?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }

    /// `canvas … saved`: its pixels join the save record.
    pub fn is_saved(&self) -> bool {
        self.0.has_word("saved")
    }
}

impl<'a> RasterDecl<'a> {
    /// The band named; None when the setting is malformed.
    pub fn band(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }
}

impl<'a> VoicesDecl<'a> {
    /// Whether it is `voices all`.
    pub fn all(&self) -> bool {
        let words: Vec<Name<'a>> = self.0.words().skip(1).collect();
        matches!(words.as_slice(), [only] if only.text == "all")
    }

    /// The voices named, in order; empty for `voices all`.
    pub fn names(&self) -> Vec<Name<'a>> {
        if self.all() {
            return Vec::new();
        }
        self.0.words().skip(1).collect()
    }
}

impl<'a> SpritesDecl<'a> {
    /// The kinds named after `keep`, in order; empty without `keep`.
    pub fn kept(&self) -> Vec<Name<'a>> {
        let mut words = self.0.words().skip(2);
        match words.next() {
            Some(w) if w.text == "keep" => words.collect(),
            _ => Vec::new(),
        }
    }
}

/// A `fn`, `proc` or `task`.
#[derive(Clone, Copy)]
pub struct Callable<'a>(pub Node<'a>);

/// A top-level `var` or `let`.
#[derive(Clone, Copy)]
pub struct Binding<'a>(pub Node<'a>);

fn params_of<'a>(n: Node<'a>) -> impl Iterator<Item = Param<'a>> + 'a {
    n.child(NodeKind::Params)
        .into_iter()
        .flat_map(|p| p.children().filter_map(Param::cast))
}

impl<'a> Callable<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn params(&self) -> impl Iterator<Item = Param<'a>> + 'a {
        params_of(self.0)
    }

    /// The written return type, `-> T`.
    pub fn ret(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn body(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> Param<'a> {
    pub fn is_inout(&self) -> bool {
        self.0.words().count() > 1 && self.0.words().next().is_some_and(|w| w.text == "inout")
    }

    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(usize::from(self.is_inout()))
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn default(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }
}

impl<'a> Binding<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(1)
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn init(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }

    /// A `var … saved`.
    pub fn is_saved(&self) -> bool {
        self.0.has_word("saved")
    }
}

impl<'a> Variant<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().next()
    }

    /// The payload's fields, in declaration order.
    pub fn fields(&self) -> impl Iterator<Item = Param<'a>> + 'a {
        params_of(self.0)
    }
}

impl<'a> ProtoField<'a> {
    /// A field marked `let`: read-only through the protocol.
    pub fn is_let(&self) -> bool {
        self.0.words().count() > 1 && self.0.words().next().is_some_and(|w| w.text == "let")
    }

    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().nth(usize::from(self.is_let()))
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }
}

impl<'a> FieldDecl<'a> {
    pub fn name(&self) -> Option<Name<'a>> {
        self.0.words().next()
    }

    pub fn ty(&self) -> Option<TypeRef<'a>> {
        self.0.child(NodeKind::Type).map(TypeRef)
    }

    pub fn default(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }
}

impl<'a> Handler<'a> {
    pub fn trigger(&self) -> Option<Trigger<'a>> {
        self.0.child(NodeKind::Trigger).map(Trigger)
    }

    /// The `when` guard.
    pub fn guard(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }

    pub fn body(&self) -> Option<Block<'a>> {
        self.0.child(NodeKind::Block).map(Block)
    }
}

impl<'a> Trigger<'a> {
    /// The trigger's words: `on hit Paddle as p` gives on, hit, Paddle, as, p.
    pub fn words(&self) -> Vec<Name<'a>> {
        self.0.words().collect()
    }

    /// A `when`-style trigger's condition expression.
    pub fn condition(&self) -> Option<Expr<'a>> {
        exprs_of(self.0).next()
    }
}

impl<'a> Item<'a> {
    /// The source text of the file the item is in.
    pub fn source_text(&self) -> &'a str {
        self.source
    }

    fn view(&self) -> Node<'a> {
        Node::new(self.node, self.source)
    }

    /// An `sfx` declared inline, its tone; None for the file form and for
    /// other items.
    pub fn sfx_tone(&self) -> Option<SfxTone<'a>> {
        self.view().children().find_map(SfxTone::cast)
    }

    /// A `shade` item's pin, `shade #346856 darkgray`; None for other
    /// items.
    pub fn shade_pin(&self) -> Option<ShadePin<'a>> {
        (self.kind == ItemKind::Shade).then(|| ShadePin(self.view()))
    }

    /// A `canvas` item's view; None for other items.
    pub fn canvas(&self) -> Option<CanvasDecl<'a>> {
        (self.kind == ItemKind::Canvas).then(|| CanvasDecl(self.view()))
    }

    pub fn callable(&self) -> Option<Callable<'a>> {
        matches!(self.kind, ItemKind::Fn | ItemKind::Proc | ItemKind::Task)
            .then(|| Callable(self.view()))
    }

    /// A top-level `var` or `let`.
    pub fn binding(&self) -> Option<Binding<'a>> {
        matches!(self.kind, ItemKind::Var | ItemKind::Const).then(|| Binding(self.view()))
    }

    pub fn variants(&self) -> Vec<Variant<'a>> {
        self.view().children().filter_map(Variant::cast).collect()
    }

    pub fn record_fields(&self) -> impl Iterator<Item = Param<'a>> + 'a {
        params_of(self.view())
    }

    /// An `event` item's payload, `name: type` each; empty for any other
    /// item.
    pub fn event_payload(&self) -> impl Iterator<Item = Param<'a>> + 'a {
        let view = (self.kind == ItemKind::Event).then(|| self.view());
        view.into_iter().flat_map(params_of)
    }

    pub fn proto_fields(&self) -> Vec<ProtoField<'a>> {
        self.view()
            .children()
            .filter_map(ProtoField::cast)
            .collect()
    }

    /// An enum's members.
    pub fn enum_members(&self) -> Vec<Name<'a>> {
        self.view().words().skip(2).collect()
    }

    /// The sprite an actor is drawn with, the word after `sprite` in
    /// `actor Hero 8x8 sprite hero { … }`.
    pub fn actor_sprite(&self) -> Option<Name<'a>> {
        if self.kind != ItemKind::Actor {
            return None;
        }
        let mut words = self.view().words();
        words.find(|w| w.text == "sprite")?;
        words.next()
    }

    /// The protocols an actor conforms to.
    pub fn conforms(&self) -> Vec<Name<'a>> {
        self.view()
            .child(NodeKind::Conforms)
            .map(|c| c.words().collect())
            .unwrap_or_default()
    }

    fn body_view(&self) -> Option<Node<'a>> {
        self.view().child(NodeKind::OwnerBody)
    }

    /// An owner's fields.
    pub fn fields(&self) -> Vec<FieldDecl<'a>> {
        self.body_view()
            .map(|b| b.children().filter_map(FieldDecl::cast).collect())
            .unwrap_or_default()
    }

    /// An owner's `sprites cycle` setting, the first if it has several.
    pub fn sprites_setting(&self) -> Option<SpritesDecl<'a>> {
        self.body_view()
            .and_then(|b| b.children().find_map(SpritesDecl::cast))
    }

    /// An owner's `sprites cycle` settings, every one in order: a second
    /// is D-SETTING-TWICE (rulings ▸ Fortieth round 10).
    pub fn sprites_settings(&self) -> impl Iterator<Item = SpritesDecl<'a>> + 'a {
        self.body_view()
            .into_iter()
            .flat_map(|b| b.children().filter_map(SpritesDecl::cast))
    }

    /// An owner's `voices` settings, every one in order; a second is
    /// D-SETTING-TWICE (rulings ▸ Fortieth round 10, question 110).
    pub fn voices_settings(&self) -> impl Iterator<Item = VoicesDecl<'a>> + 'a {
        self.body_view()
            .into_iter()
            .flat_map(|b| b.children().filter_map(VoicesDecl::cast))
    }

    /// An owner's `hud` settings, every one in order.
    pub fn hud_settings(&self) -> impl Iterator<Item = HudDecl<'a>> + 'a {
        self.body_view()
            .into_iter()
            .flat_map(|b| b.children().filter_map(HudDecl::cast))
    }

    /// An owner's `messages` settings, every one in order.
    pub fn messages_settings(&self) -> impl Iterator<Item = MessagesDecl<'a>> + 'a {
        self.body_view()
            .into_iter()
            .flat_map(|b| b.children().filter_map(MessagesDecl::cast))
    }

    /// An owner's `raster` settings, every one in order: a scene shows
    /// each band it names (rulings ▸ Thirty-third round 4).
    pub fn raster_settings(&self) -> impl Iterator<Item = RasterDecl<'a>> + 'a {
        self.body_view()
            .into_iter()
            .flat_map(|b| b.children().filter_map(RasterDecl::cast))
    }

    /// A pool declared `recycle`: a full pool's spawn reuses its oldest
    /// member (rulings ▸ Thirty-first round). False for other items.
    pub fn pool_recycles(&self) -> bool {
        if self.kind != ItemKind::Pool {
            return false;
        }
        // The word after the size's `]`, so a pool named `recycle` is not one.
        let mut after_size = false;
        self.view().elements().any(|el| match el {
            Element::Token(t) if t.kind == TokenKind::RBrack => {
                after_size = true;
                false
            }
            Element::Token(t) => after_size && t.kind == TokenKind::Ident,
            Element::Node(_) => false,
        })
    }

    /// An owner's handlers.
    pub fn handlers(&self) -> Vec<Handler<'a>> {
        self.body_view()
            .map(|b| b.children().filter_map(Handler::cast).collect())
            .unwrap_or_default()
    }

    /// An owner's script, or a test's statements.
    pub fn script(&self) -> Vec<Stmt<'a>> {
        let body = self
            .body_view()
            .or_else(|| self.view().child(NodeKind::TestBlock));
        body.map(|b| stmts_of(b).collect()).unwrap_or_default()
    }

    /// The words of the item's own tokens: `pool shots: Shot[8]` gives pool,
    /// shots, Shot.
    pub fn item_words(&self) -> Vec<Name<'a>> {
        self.view().words().collect()
    }
}
