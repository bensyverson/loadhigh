//! Typed views over the CST: each wraps a node of one kind and reads its
//! parts. They borrow the tree and the source; nothing is copied, so a view
//! is as lossless as the tree under it. The views of statements,
//! expressions, types, patterns, declarations and tables are in the
//! submodules and re-exported here.

mod array_rule;
mod chain;
mod condition;
mod decl;
mod expr;
mod forms;
mod node;
mod sprite;
mod stmt;
mod table;
mod template;

pub use condition::{Clause, GuardStmt, IfBranch, LetClause, UnwrapClause};
pub use sprite::{GotoStmt, PartShift, ShiftEntry, SpritePart};
pub use template::{Hole, TemplatePart, TextPart};

pub use decl::{
    Binding, Callable, CanvasDecl, FieldDecl, Handler, HudDecl, HudOverlay, MessagesDecl, Param,
    ProtoField, RasterDecl, SfxTone, ShadePin, SpritesDecl, Trigger, Variant, VoicesDecl,
};
pub use expr::{
    Arg, ArrayRule, AwaitExpr, BinExpr, BinOp, CallExpr, CastExpr, CastKind, CoalesceExpr, Expr,
    FieldExpr, IfExpr, ImplicitMember, IndexExpr, IsExpr, ListExpr, LitKind, Literal, MapOf,
    NameRef, OptFieldExpr, ParenExpr, Pattern, Place, SceneMap, SpawnExpr, TupleExpr, TypeRef,
    UnOp, UnaryExpr, exprs_of,
};
pub use forms::{PatternShape, PlaceSeg, TypeShape};
pub use node::{Element, Node};
pub use stmt::{
    Arm, AssignStmt, Block, CallStmt, ForStmt, IfLetStmt, IfStmt, LetStmt, MatchStmt, SpawnStmt,
    Stmt, StmtKind, VarStmt, stmts_of,
};
pub use table::{Cell, Row};

use crate::cst::SyntaxNode;
use crate::syntax_kind::NodeKind;
use crate::token::{Token, TokenKind};

/// A whole file.
#[derive(Clone, Copy)]
pub struct SourceFile<'a> {
    node: &'a SyntaxNode,
    source: &'a str,
}

impl<'a> SourceFile<'a> {
    pub fn new(node: &'a SyntaxNode, source: &'a str) -> Self {
        SourceFile { node, source }
    }

    pub fn syntax(&self) -> &'a SyntaxNode {
        self.node
    }

    pub fn source(&self) -> &'a str {
        self.source
    }

    /// The top-level items, in order (error nodes left out).
    pub fn items(&self) -> impl Iterator<Item = Item<'a>> + 'a {
        let source = self.source;
        self.node.nodes().filter_map(move |n| {
            ItemKind::of(n.kind).map(|kind| Item {
                kind,
                node: n,
                source,
            })
        })
    }
}

/// What a top-level item declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Game,
    Use,
    Const,
    Var,
    Rng,
    Enum,
    Union,
    Record,
    Protocol,
    Table,
    Map,
    Sprite,
    Tiles,
    Animtiles,
    Picture,
    /// `canvas pad 128x96 [saved]`, pixels the program draws into (02
    /// Revision 1541; 04 §7 ▸ Canvases).
    Canvas,
    Font,
    Sfx,
    Song,
    Palette,
    /// `shade #346856 darkgray`: one color pinned to a DMG shade ahead of
    /// every automatic rule (question 993; project/2026-11-21-dmg-shade-table.md
    /// ▸ 1). Declares no name, so no handle or type names it.
    Shade,
    Tilepal,
    Tileprops,
    Fn,
    Proc,
    Task,
    Asm,
    Actor,
    Pool,
    Scene,
    Start,
    Test,
    Raster,
    /// `event NAME(payload)`, an event's declaration (rulings ▸
    /// Eighty-first round 4).
    Event,
}

impl ItemKind {
    fn of(kind: NodeKind) -> Option<ItemKind> {
        use NodeKind as N;
        Some(match kind {
            N::Game => ItemKind::Game,
            N::Use => ItemKind::Use,
            N::Const => ItemKind::Const,
            N::Var => ItemKind::Var,
            N::Rng => ItemKind::Rng,
            N::Enum => ItemKind::Enum,
            N::Union => ItemKind::Union,
            N::Record => ItemKind::Record,
            N::Protocol => ItemKind::Protocol,
            N::Table => ItemKind::Table,
            N::Map => ItemKind::Map,
            N::Sprite => ItemKind::Sprite,
            N::Tiles => ItemKind::Tiles,
            N::Animtiles => ItemKind::Animtiles,
            N::Picture => ItemKind::Picture,
            N::Canvas => ItemKind::Canvas,
            N::Font => ItemKind::Font,
            N::Sfx => ItemKind::Sfx,
            N::Song => ItemKind::Song,
            N::Palette => ItemKind::Palette,
            N::Shade => ItemKind::Shade,
            N::Tilepal => ItemKind::Tilepal,
            N::Tileprops => ItemKind::Tileprops,
            N::Fn => ItemKind::Fn,
            N::Proc => ItemKind::Proc,
            N::Task => ItemKind::Task,
            N::AsmItem => ItemKind::Asm,
            N::Actor => ItemKind::Actor,
            N::Pool => ItemKind::Pool,
            N::Scene => ItemKind::Scene,
            N::StartItem => ItemKind::Start,
            N::Test => ItemKind::Test,
            N::Raster => ItemKind::Raster,
            N::Event => ItemKind::Event,
            _ => return None,
        })
    }
}

/// One top-level item.
#[derive(Clone, Copy)]
pub struct Item<'a> {
    pub kind: ItemKind,
    node: &'a SyntaxNode,
    source: &'a str,
}

/// A member of an actor's or scene's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    /// `map`, `hud`, `messages`, `sprites`, `voices` or `raster`: a scene
    /// setting.
    SceneSetting(SceneSetting),
    Field,
    Handler,
    /// A statement of the script.
    Statement,
}

/// The scene settings (rulings ▸ Twelfth round 19; `sprites`: Thirty-first
/// round; `voices`: Thirty-fifth round 1; `raster`: Twenty-sixth round 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneSetting {
    Map,
    Hud,
    Messages,
    Sprites,
    Voices,
    Raster,
}

impl SceneSetting {
    pub const fn word(self) -> &'static str {
        match self {
            SceneSetting::Map => "map",
            SceneSetting::Hud => "hud",
            SceneSetting::Messages => "messages",
            SceneSetting::Sprites => "sprites",
            SceneSetting::Voices => "voices",
            SceneSetting::Raster => "raster",
        }
    }
}

/// One member of an owner body.
#[derive(Clone, Copy)]
pub struct Member<'a> {
    pub kind: MemberKind,
    pub node: &'a SyntaxNode,
}

/// A named token: its text and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name<'a> {
    pub text: &'a str,
    pub token: Token,
}

impl<'a> Item<'a> {
    pub fn syntax(&self) -> &'a SyntaxNode {
        self.node
    }

    /// The declared name: the first word after the keyword (for `asm`,
    /// after `fn` or `proc`). None for `use`, a shade item (its color is
    /// its identity, not a name anything can reference) and malformed
    /// items.
    pub fn name(&self) -> Option<Name<'a>> {
        let skip = match self.kind {
            ItemKind::Use | ItemKind::Shade => return None,
            ItemKind::Asm => 2,
            _ => 1,
        };
        self.words().nth(skip)
    }

    fn words(&self) -> impl Iterator<Item = Name<'a>> + 'a {
        let source = self.source;
        self.node
            .significant_tokens()
            .filter(|t| t.kind == TokenKind::Ident)
            .map(move |t| Name {
                text: t.text(source),
                token: t,
            })
    }

    /// An actor's or scene's members; empty for other items.
    pub fn members(&self) -> Vec<Member<'a>> {
        let Some(body) = self.node.nodes().find(|n| n.kind == NodeKind::OwnerBody) else {
            return Vec::new();
        };
        body.nodes()
            .filter(|n| n.kind != NodeKind::Error)
            .map(|n| Member {
                kind: match n.kind {
                    NodeKind::MapDecl => MemberKind::SceneSetting(SceneSetting::Map),
                    NodeKind::HudDecl => MemberKind::SceneSetting(SceneSetting::Hud),
                    NodeKind::MessagesDecl => MemberKind::SceneSetting(SceneSetting::Messages),
                    NodeKind::SpritesDecl => MemberKind::SceneSetting(SceneSetting::Sprites),
                    NodeKind::VoicesDecl => MemberKind::SceneSetting(SceneSetting::Voices),
                    NodeKind::RasterDecl => MemberKind::SceneSetting(SceneSetting::Raster),
                    NodeKind::Field => MemberKind::Field,
                    NodeKind::Handler => MemberKind::Handler,
                    _ => MemberKind::Statement,
                },
                node: n,
            })
            .collect()
    }

    /// A `font` item's width word, `fixed` or `variable`, after its name:
    /// a font may be named `fixed` (review rv107 F2).
    pub fn font_width(&self) -> Option<Name<'a>> {
        self.words()
            .skip(2)
            .find(|w| matches!(w.text, "fixed" | "variable"))
    }

    /// An `animtiles` item's frame lists, each as its frame names, with the
    /// list's node (for its position).
    pub fn frame_lists(&self) -> Vec<(&'a SyntaxNode, Vec<Name<'a>>)> {
        self.child_name_lists(NodeKind::Animframes)
    }

    /// An `asm` item's raw bodies, each as its target tag.
    pub fn asm_targets(&self) -> Vec<Name<'a>> {
        self.child_name_lists(NodeKind::AsmBody)
            .into_iter()
            .filter_map(|(_, names)| names.first().copied())
            .collect()
    }

    /// A `sprite` item's overrides: each target name and its file's text.
    pub fn sprite_overrides(&self) -> Vec<(Name<'a>, &'a str)> {
        let source = self.source;
        self.node
            .nodes()
            .filter(|n| n.kind == NodeKind::SpriteOverride)
            .filter_map(|n| {
                let mut toks = n.significant_tokens();
                let target = toks.next()?;
                let file = toks.next()?;
                Some((
                    Name {
                        text: target.text(source),
                        token: target,
                    },
                    file.text(source),
                ))
            })
            .collect()
    }

    fn child_name_lists(&self, kind: NodeKind) -> Vec<(&'a SyntaxNode, Vec<Name<'a>>)> {
        let source = self.source;
        self.node
            .nodes()
            .filter(|n| n.kind == kind)
            .map(|n| {
                let names = n
                    .significant_tokens()
                    .filter(|t| t.kind == TokenKind::Ident)
                    .map(|t| Name {
                        text: t.text(source),
                        token: t,
                    })
                    .collect();
                (n, names)
            })
            .collect()
    }
}
