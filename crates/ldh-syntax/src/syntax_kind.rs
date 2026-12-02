//! The node kinds: one per grammar rule the tree keeps, named after the
//! rule (the rule names are the retired Lark grammar's).

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    SourceFile,
    /// Tokens the parser skipped to recover from an error.
    Error,
    // Items.
    Game,
    Use,
    Path,
    Const,
    Var,
    Rng,
    Enum,
    Union,
    Variant,
    Record,
    Protocol,
    ProtoField,
    Params,
    Param,
    Table,
    Row,
    Cell,
    Map,
    MapOpt,
    LegendEntry,
    Sprite,
    SpriteOverride,
    /// `part hat from "hats.png" (bare, wide)` (rulings ▸ Thirty-seventh
    /// round 2 and 3).
    SpritePart,
    /// `shift who.froggy (sing: (0, -5)) except (shades)`, a later part's
    /// pixel offsets per frame (04 §7 ▸ Sprite parts, shifts).
    PartShift,
    /// `sing: (0, -5)`, one frame's offset in a shift.
    ShiftEntry,
    Anims,
    AnimDef,
    Tiles,
    Animtiles,
    Animframes,
    Picture,
    /// `canvas pad 128x96 saved`, a rectangle of pixels in RAM (02
    /// Revision 1541).
    Canvas,
    Font,
    Sfx,
    /// `tone E6 to A6 for 4`, an `sfx` declared inline (rulings ▸
    /// Ninety-fourth round 5, question 608).
    SfxTone,
    Song,
    Palette,
    /// `shade #346856 darkgray`, a color pinned to a DMG shade (question
    /// 993).
    Shade,
    Tilepal,
    Tileprops,
    Prop,
    Fn,
    Proc,
    Task,
    AsmItem,
    AsmParams,
    AsmParam,
    AsmBody,
    Effect,
    Actor,
    Conforms,
    Scene,
    OwnerBody,
    MapDecl,
    HudDecl,
    /// `overlay 9` or `overlay 9..11` in a `hud` setting (rulings ▸
    /// Eighty-ninth round 1, question 570).
    HudOverlay,
    MessagesDecl,
    /// `sprites cycle keep Ship, Boss` (rulings ▸ Thirty-first round).
    SpritesDecl,
    /// `voices pulse2, noise` or `voices all` (rulings ▸ Thirty-fifth round
    /// 1).
    VoicesDecl,
    /// `raster road`, the band a scene shows (rulings ▸ Twenty-sixth round
    /// 2).
    RasterDecl,
    Field,
    Pool,
    StartItem,
    Handler,
    Trigger,
    Raster,
    /// `event NAME(payload)` (rulings ▸ Eighty-first round 4).
    Event,
    Band,
    Test,
    TestBlock,
    TestStmt,
    // Statements.
    Block,
    LetStmt,
    VarStmt,
    Assign,
    CallStmt,
    IfStmt,
    IfLet,
    /// `guard CLAUSES else { … }` (rulings ▸ Forty-seventh round 9).
    GuardStmt,
    /// A condition's clause `let PATTERN = e`.
    LetClause,
    /// A condition's clause `let NAME`, the optional unwrapped in place.
    UnwrapClause,
    MatchStmt,
    Arm,
    WhileStmt,
    LoopStmt,
    RepeatStmt,
    ForStmt,
    BreakStmt,
    ContinueStmt,
    ReturnStmt,
    SpawnStmt,
    KillStmt,
    GotoStmt,
    EmitStmt,
    PlayStmt,
    MusicStmt,
    AnimStmt,
    TextStmt,
    Speed,
    AwaitStmt,
    WaitStmt,
    YieldStmt,
    RaceStmt,
    ParStmt,
    SuspendStmt,
    CutStmt,
    AllowStmt,
    WaitExpr,
    MenuSrc,
    MenuOpt,
    Pattern,
    Place,
    // Expressions.
    BinExpr,
    UnaryExpr,
    CastExpr,
    IsExpr,
    FieldExpr,
    /// `b?.vx`: a field reached through an optional, skipped when it is
    /// none (rulings ▸ Fifty-first round 12).
    OptFieldExpr,
    /// `a ?? d`: `a`'s value, or `d` when `a` is none (rulings ▸ Fifty-first
    /// round 12 and 16).
    CoalesceExpr,
    MapOf,
    IndexExpr,
    CallExpr,
    SceneMap,
    /// `.down`, `.Fight`: an enum member or union variant typed by the
    /// expected type (rulings ▸ Twenty-fifth round 1).
    ImplicitMember,
    Literal,
    /// `{n:3}` in a string literal that stands as an expression: `{`, the
    /// hole's expression, an optional `:` and format, `}` (rulings ▸
    /// Forty-second round 5).
    Hole,
    NameRef,
    ParenExpr,
    TupleExpr,
    ListExpr,
    /// `[for i in 0..N: e]`: an array written as a rule (rulings ▸
    /// Thirty-third round 1).
    ArrayRule,
    IfExpr,
    SpawnExpr,
    AwaitExpr,
    Args,
    Arg,
    FieldInit,
    /// `32k`: a manifest setting's value in kibibytes (rulings ▸
    /// Eighty-fifth round 1).
    Kilobytes,
    Type,
}
