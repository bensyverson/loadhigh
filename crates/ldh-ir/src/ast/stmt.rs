//! Statements, patterns and bodies (design part 12 ▸ The core language,
//! Statements). Every statement in part 12's list is one variant here.

use super::call::{Call, Spawn, Speed, Wait};
use super::expr::Expr;
use super::glyphs::Glyphs;
use super::origin::Origin;
use super::place::Place;
use super::ty::{
    AnimIx, AssetId, EventId, KindId, LocalSlot, MemberIx, PoolId, ProtocolId, RowIx, SceneId,
    TableId, Type, VariantIx,
};
use crate::input::Button;

/// A body's code: its locals (hidden ones included) and its statements.
/// Every [`LocalSlot`] in the statements indexes `locals`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Body {
    pub locals: Vec<Local>,
    pub block: Block,
}

/// A local's declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    /// None for a hidden local, which no source names.
    pub name: Option<String>,
    pub ty: Type,
    pub mutability: Mutability,
}

/// `let` or `var`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mutability {
    Let,
    Var,
}

/// A block of statements, run in order.
pub type Block = Vec<Stmt>;

/// A statement and its origin.
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub origin: Origin,
    pub kind: StmtKind,
}

/// Where a name is bound: its slot, and the binder's own origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binder {
    pub slot: LocalSlot,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// A statement whose typing failed (part 12 ▸ The typed AST, Revision
    /// 960): only in a refused program's tree.
    Error,
    /// `let` or `var` of one binder (the slot's [`Local`] says which).
    Let {
        binder: Binder,
        value: Expr,
    },
    /// A destructuring `let`: every value is evaluated, in order, in the
    /// scope before the statement, then every binder is bound (part 12
    /// Revision 1, F2).
    Destructure {
        bindings: Vec<(Binder, Expr)>,
    },
    Assign {
        place: Place,
        value: Expr,
    },
    Call(Call),
    /// `if` with its clauses, run in order, and one `else`; `else if` is an
    /// `If` alone in the `else` block.
    If {
        clauses: Vec<Clause>,
        then: Block,
        otherwise: Option<Block>,
    },
    /// `guard CLAUSES else { … }`; its binders stay bound after it.
    Guard {
        clauses: Vec<Clause>,
        otherwise: Block,
    },
    Match {
        scrutinee: Expr,
        arms: Vec<Arm>,
    },
    While {
        cond: Expr,
        max: Option<Expr>,
        body: Block,
    },
    Repeat {
        count: Expr,
        body: Block,
    },
    For {
        source: ForSource,
        body: Block,
    },
    Break,
    Continue,
    Return(Option<Expr>),
    Wait(WaitFor),
    /// `await …` as a statement, its value dropped.
    Await(Wait),
    Race {
        branches: Vec<Block>,
        finally: Option<Block>,
    },
    Par {
        branches: Vec<Block>,
        finally: Option<Block>,
    },
    /// The spawn statement; `otherwise` runs when the pool is full.
    Spawn {
        spawn: Spawn,
        otherwise: Option<Block>,
    },
    /// `emit E(args)`, the arguments in payload order.
    Emit {
        event: EventId,
        args: Vec<Expr>,
    },
    Kill(KillTarget),
    Goto {
        scene: SceneId,
        seamless: Option<Seamless>,
    },
    Cut {
        fade: Option<u16>,
        body: Block,
    },
    Suspend {
        which: Suspended,
        body: Block,
    },
    AllowTear(Block),
    /// `play e`, a sound effect: an `sfx` handle, a sound's name or a
    /// value holding one (09 ▸ Handles are run-time values).
    Play(Expr),
    Music(Music),
    /// `anim NAME` (an animation of the actor's sprite) or `anim none`.
    Anim(Option<AnimIx>),
    Text(TextStmt),
    /// A statement only a test may hold.
    Test(TestStmt),
}

/// A clause of an `if` or `guard`.
#[derive(Clone, Debug, PartialEq)]
pub enum Clause {
    /// A condition, a `bool`.
    Test(Expr),
    /// `let P = e`, `e` optional (or a chain), `P` matched against its
    /// value; `e` may be a spawn.
    Let { pattern: Pattern, value: Expr },
}

/// A `match` arm.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    pub origin: Origin,
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Block,
}

/// A pattern, typed by what it matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub ty: Type,
    pub origin: Origin,
    pub kind: PatternKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PatternKind {
    /// `_`.
    Wild,
    Bind(Binder),
    /// A number or `bool`, fitted to the matched type.
    Const(ldh_tables::Value),
    /// A text literal, as its glyphs.
    Text(Glyphs),
    Member(MemberIx),
    Row(TableId, RowIx),
    /// A union variant, one sub-pattern per payload field.
    Variant {
        variant: VariantIx,
        fields: Vec<Pattern>,
    },
    /// `none` against an optional. Part 03 designs no `none` arm; the
    /// checker accepts one today, so the tree can hold it.
    None,
    /// `(p, q)` against a `v2` or `vel2`.
    Tuple(Vec<Pattern>),
}

/// The five `for` forms, each its own (part 12: the kill rule and the
/// loop-must-wait exemptions belong to the form). A `_` binder is a slot
/// nothing reads.
#[derive(Clone, Debug, PartialEq)]
pub enum ForSource {
    /// `for i in from..to` or `from..=to`.
    Range {
        binder: Binder,
        from: Expr,
        to: Expr,
        inclusive: bool,
    },
    /// `for x in e` or `for (i, x) in e` over an array or a ring.
    Elements {
        index: Option<Binder>,
        item: Binder,
        source: Expr,
    },
    /// `for a in pool` or `for (i, a) in pool`, of a pool's type (`Pool`,
    /// or a protocol's pool parameter, `ProtocolPool`, whose `a` is a
    /// reference of the protocol); `i` counts the slots.
    Pool {
        index: Option<Binder>,
        item: Binder,
        pool: Expr,
    },
    /// `for a in Protocol`, the live actors conforming to it.
    Protocol { item: Binder, protocol: ProtocolId },
    /// `for r in t` or `for (k, r) in t`.
    Table {
        row: Option<Binder>,
        item: Binder,
        table: TableId,
    },
}

/// A wait statement.
#[derive(Clone, Debug, PartialEq)]
pub enum WaitFor {
    /// `wait n`.
    Frames(Expr),
    Until(Expr),
    Press(Button),
    Release(Button),
    Yield,
}

#[derive(Clone, Debug, PartialEq)]
pub enum KillTarget {
    /// `kill`, or `kill self`.
    SelfActor,
    Actor(Expr),
}

/// `seamless`, with an optional `fade n`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seamless {
    pub fade: Option<u16>,
}

/// What a `suspend` stops.
#[derive(Clone, Debug, PartialEq)]
pub enum Suspended {
    Others,
    /// `suspend walkers, shots { }`: the named pools and kinds, as written
    /// (04 ▸ 5: "freezes named pools or kinds").
    Named(Vec<Frozen>),
}

/// One name of a named `suspend`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frozen {
    /// Every actor of the kind, single or in any pool.
    Kind(KindId),
    /// The pool's members only, not its kind's actors elsewhere.
    Pool(PoolId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Music {
    /// `music e`, a `song` handle: a song's name or a value holding one
    /// (09 ▸ Handles are run-time values).
    Play(Expr),
    Stop,
    Pause,
    /// `music rewind`: the current song again from its beginning, in the
    /// state it is in (04 §7a ▸ Music, Revision 1369).
    Rewind,
}

/// `text e at (x, y)` and its options.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStmt {
    pub text: Expr,
    pub x: Expr,
    pub y: Expr,
    pub layer: Option<Layer>,
    pub font: Option<AssetId>,
    pub speed: Option<Speed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Bg,
    Fixed,
}

/// A test's own statements (07 ▸ ldh test).
#[derive(Clone, Debug, PartialEq)]
pub enum TestStmt {
    /// `set place = e`.
    Set {
        place: Place,
        value: Expr,
    },
    Press(Vec<Button>),
    Release(Button),
    /// `hold b for n`.
    HoldFor {
        button: Button,
        frames: Expr,
    },
    /// `hold b until c within n`.
    HoldUntil {
        button: Button,
        cond: Expr,
        within: Expr,
    },
    Tick(Expr),
    Expect(Expr),
    /// `expect within n: c`.
    ExpectWithin {
        frames: Expr,
        cond: Expr,
    },
    Screen {
        path: String,
        masks: Vec<Mask>,
    },
    Seed(u16),
    Sav(String),
    PowerCycle,
}

/// A region a screenshot comparison ignores.
#[derive(Clone, Debug, PartialEq)]
pub enum Mask {
    Hud,
    /// A mask named by an identifier (`sprites`, `edits`, an actor kind);
    /// its set is 07's and not closed yet.
    Named(String),
}
