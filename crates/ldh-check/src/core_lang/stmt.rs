//! The Core's statements, patterns and declarations (design part 12 ▸ The
//! core language). A statement the elaborator reads closely has its own
//! form; the presentation and test statements but `set`, `goto` and `cut` are
//! [`StmtKind::Form`], their CST node with every operand and block
//! desugared, since no sugar row touches them.

use ldh_ir::ast::{FileId, Origin, Span};
use ldh_syntax::ast::{ItemKind, Node, TypeRef};

use super::tree::{Arg, Call, Expr, Ident, Place, Spawn, Temp, Wait};

pub(crate) struct Block<'a> {
    pub stmts: Vec<Stmt<'a>>,
    pub origin: Origin,
}

pub(crate) struct Stmt<'a> {
    pub kind: StmtKind<'a>,
    pub origin: Origin,
}

pub(crate) enum StmtKind<'a> {
    /// `let`/`var` of one binder (a name, `_` or a hidden local).
    Let {
        mutable: bool,
        pattern: Pattern<'a>,
        ty: Option<TypeRef<'a>>,
        value: Option<Expr<'a>>,
    },
    /// `let (a, b) = (x, y)`: every value evaluated in the scope before the
    /// statement, then every binder bound (part 12 ▸ The sugar table).
    Destructure {
        binders: Vec<Pattern<'a>>,
        values: Vec<Expr<'a>>,
    },
    Assign {
        place: Place<'a>,
        value: Expr<'a>,
    },
    Call(Call<'a>),
    /// The clauses of each branch run in order; `else_block` is shared.
    If {
        branches: Vec<Branch<'a>>,
        else_block: Option<Block<'a>>,
    },
    Guard {
        clauses: Vec<Clause<'a>>,
        else_block: Option<Block<'a>>,
    },
    Match {
        scrutinee: Option<Expr<'a>>,
        arms: Vec<Arm<'a>>,
    },
    While {
        cond: Expr<'a>,
        max: Option<Expr<'a>>,
        body: Block<'a>,
    },
    Repeat {
        count: Option<Expr<'a>>,
        body: Block<'a>,
    },
    For {
        pattern: Option<Pattern<'a>>,
        iterable: Option<Expr<'a>>,
        body: Block<'a>,
    },
    Break,
    Continue,
    Return(Option<Expr<'a>>),
    Wait(WaitFor<'a>),
    Yield,
    Await(Wait<'a>),
    /// `race` or `par`, with its `finally`.
    Race {
        par: bool,
        blocks: Vec<Block<'a>>,
        finally: Option<Block<'a>>,
    },
    Spawn {
        spawn: Spawn<'a>,
        else_block: Option<Block<'a>>,
    },
    /// `emit E(args)`: the arguments as written (an event's payload types
    /// are inferred from its emits, 04:30).
    Emit {
        event: Option<Ident<'a>>,
        args: Vec<Arg<'a>>,
    },
    /// `kill` of `self` (None) or of an expression.
    Kill(Option<Expr<'a>>),
    /// `suspend others { … }` (empty `names`) or `suspend A, B { … }`.
    Suspend {
        names: Vec<Ident<'a>>,
        body: Block<'a>,
    },
    AllowTear(Block<'a>),
    /// A test's `set place = e`: the place typed as a write's, the value
    /// held to it (part 12 ▸ Positions: `Exactly(T)`), and no write rule
    /// applied, since a test may set what a body may not (02 ▸ Tests).
    Set {
        place: Place<'a>,
        value: Option<Expr<'a>>,
    },
    /// A statement no sugar row touches, read through its node.
    Form {
        node: Node<'a>,
        operands: Vec<Expr<'a>>,
        blocks: Vec<Block<'a>>,
    },
}

/// The name a `play` or `music` form plays, a word and no expression in
/// the CST: a sound's or song's name, or a value holding one's handle (09
/// ▸ Handles are run-time values). None for `music stop`, `music pause`
/// and `music rewind`, and for any other form. The resolver resolves it as a value
/// and the elaborator reads it, both at [`played_origin`].
pub(crate) fn played_name(node: Node<'_>) -> Option<Ident<'_>> {
    use ldh_syntax::ast::StmtKind as Syn;
    match Syn::of(node.kind())? {
        Syn::Play | Syn::Music => {}
        _ => return None,
    }
    let name = node.words().nth(1).map(Ident::of)?;
    (!matches!(name.text, "stop" | "pause" | "rewind") || Syn::of(node.kind()) == Some(Syn::Play))
        .then_some(name)
}

/// Where a played name is recorded: a token has no CST node, so a hidden
/// origin at its span, which the side tables do not key.
pub(crate) fn played_origin(file: u32, name: Ident<'_>) -> Origin {
    Origin::hidden(FileId(file), name.span, ldh_ir::ast::Hidden::Implied)
}

pub(crate) enum WaitFor<'a> {
    Frames(Option<Expr<'a>>),
    Until(Option<Expr<'a>>),
    Press(Option<Ident<'a>>),
    Release(Option<Ident<'a>>),
}

pub(crate) struct Branch<'a> {
    pub clauses: Vec<Clause<'a>>,
    pub block: Block<'a>,
}

pub(crate) enum Clause<'a> {
    Test(Expr<'a>),
    /// `let P = e`. `unwrap_in_place` marks `if let NAME`'s clause, `let
    /// NAME = NAME`, so the shadowing lints see no new name.
    Let {
        pattern: Pattern<'a>,
        value: Option<Expr<'a>>,
        unwrap_in_place: bool,
        origin: Origin,
    },
}

pub(crate) struct Arm<'a> {
    pub pattern: Option<Pattern<'a>>,
    pub guard: Option<Expr<'a>>,
    pub body: ArmBody<'a>,
    pub origin: Origin,
}

pub(crate) enum ArmBody<'a> {
    Block(Block<'a>),
    Value(Expr<'a>),
    Missing,
}

pub(crate) struct Pattern<'a> {
    pub kind: PatternKind<'a>,
    pub origin: Origin,
}

pub(crate) enum PatternKind<'a> {
    Wildcard,
    /// One name with no payload: a binder, in a `match` arm too, whatever
    /// is declared (patterns.rs ▸ bind_pattern; 03 Revision 17). Only the
    /// matched type can make it a member written bare, an error.
    Name(Ident<'a>),
    Temp(Temp),
    /// `true`, `false`, `none`, `back`.
    Keyword(&'a str),
    Literal(&'a str),
    Path {
        path: Vec<Ident<'a>>,
        subs: Option<Vec<Pattern<'a>>>,
    },
    Member {
        name: Ident<'a>,
        subs: Option<Vec<Pattern<'a>>>,
    },
    Tuple(Vec<Pattern<'a>>),
}

/// A declaration, in its own shape (part 12 ▸ The core language ▸
/// Declarations). Kinds the elaborator does not read through the Core
/// (assets but a map's legend arguments, sprites, the manifest, `rng`,
/// `start`, pools; program_decls.rs reads their facts from the symbols
/// and the CST) are [`ItemBody::Other`].
pub(crate) struct Item<'a> {
    pub kind: ItemKind,
    pub name: Option<Ident<'a>>,
    pub body: ItemBody<'a>,
    pub origin: Origin,
}

pub(crate) enum ItemBody<'a> {
    Callable {
        params: Vec<Param<'a>>,
        ret: Option<TypeRef<'a>>,
        body: Option<Block<'a>>,
    },
    /// A top-level `var` or typed `let`; an untyped `let` too, whose uses
    /// are its literal when it is one.
    Binding {
        ty: Option<TypeRef<'a>>,
        init: Option<Expr<'a>>,
    },
    /// An actor or a scene.
    Owner {
        fields: Vec<Param<'a>>,
        /// A scene's settings, in order (`map`, `hud`, `messages`,
        /// `sprites cycle`, `voices`, `raster`); an actor has none that
        /// parse cleanly (D-SCENE-SETTING-IN-ACTOR).
        settings: Vec<Setting<'a>>,
        handlers: Vec<Handler<'a>>,
        script: Block<'a>,
    },
    /// A table: its columns as written, and its rows, each cell a position
    /// with an expected type (part 12 ▸ Positions).
    Table {
        columns: Vec<Ident<'a>>,
        rows: Vec<Row<'a>>,
    },
    /// `raster NAME target { lines A..B: e … }`: the target as written
    /// (`scroll.x`), and the bands.
    Raster {
        target: String,
        bands: Vec<Band<'a>>,
    },
    Test {
        /// The scene a test runs in (`test t in S`), whose fields its
        /// body names bare.
        scene: Option<Ident<'a>>,
        script: Block<'a>,
    },
    /// A record's fields, or a union's variants' payloads.
    Record {
        fields: Vec<Param<'a>>,
    },
    /// `event E(name: type, …)`: an event's payload (rulings ▸ Eighty-first
    /// round 4).
    Event {
        payload: Vec<Param<'a>>,
    },
    Union {
        variants: Vec<(Option<Ident<'a>>, Vec<Param<'a>>)>,
    },
    /// The manifest: its `edition:`, a position expecting an unsigned
    /// integer (part 12 Revision 49). Its other settings are read from
    /// the CST (game_decl.rs).
    Game {
        edition: Option<Expr<'a>>,
    },
    /// A map: its text literal as written, and each legend entry whose
    /// spawn has arguments (`'w': spawn Walker(pos: (4, 0))`), with its
    /// character literal (`'w'`). Its other data is read from the CST
    /// (asset_maps.rs).
    Map {
        raw: Option<&'a str>,
        spawns: Vec<(&'a str, Spawn<'a>)>,
    },
    Other,
}

/// A scene setting, read through its node; `map`'s map (`NAME` or
/// `NAME[n]`) as an expression.
pub(crate) struct Setting<'a> {
    pub node: Node<'a>,
    pub map: Option<Expr<'a>>,
    pub origin: Origin,
}

/// A table's row: its label, if written, and its cells.
pub(crate) struct Row<'a> {
    pub name: Option<Ident<'a>>,
    pub cells: Vec<Expr<'a>>,
    pub origin: Origin,
}

/// `lines from..to: value`; a bound the parser did not complete is None.
pub(crate) struct Band<'a> {
    pub from: Option<i64>,
    pub to: Option<i64>,
    /// Where `from` and `to` are written, each as far as parsed.
    pub lines_at: [Option<Span>; 2],
    pub value: Expr<'a>,
    pub origin: Origin,
}

/// A parameter, a field or a payload field, with its default.
pub(crate) struct Param<'a> {
    pub name: Option<Ident<'a>>,
    pub inout: bool,
    pub ty: Option<TypeRef<'a>>,
    pub default: Option<Expr<'a>>,
    pub origin: Origin,
}

pub(crate) struct Handler<'a> {
    pub trigger: Option<Node<'a>>,
    /// A `when`-style trigger's condition.
    pub condition: Option<Expr<'a>>,
    /// The `when` guard after the trigger.
    pub guard: Option<Expr<'a>>,
    pub body: Option<Block<'a>>,
    pub origin: Origin,
}

/// A program's Core: each file's declarations, in order.
pub(crate) struct Program<'a> {
    pub files: Vec<Vec<Item<'a>>>,
    /// The parentheses the Core drops: the text of each parenthesized
    /// expression, by file and span, to its outermost parentheses. A node
    /// keeps its own CST link, so the side tables are keyed as today's
    /// checker keys them; a message naming an operand, or a fix replacing
    /// one, takes the written span instead (part 12 ▸ Origins).
    pub parens: Parens,
}

/// See [`Program::parens`].
pub(crate) type Parens = std::collections::HashMap<(FileId, Span), Span>;
