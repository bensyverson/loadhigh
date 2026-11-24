//! What stops a run: a debug check (04 ▸ 6, 04 ▸ 4; `ldh run` exits 1 on
//! one), or a construct this interpreter does not run yet.

use ldh_tables::{ArithError, Narrowing, Scalar, Value};

/// A debug check that fired: the program did something 04 makes an
/// interpreter error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugCheck {
    /// A checked `as` whose value the target type cannot hold (04 ▸ 6,
    /// `as`).
    Narrowing(Narrowing),
    /// `as` from an integer to an enum with no member of that index (04 ▸
    /// 6, `as` to an enum).
    EnumRange { value: i64, members: usize },
    /// Integer or fixed-point `/` or `%` by zero (04 ▸ 6, integer `/`).
    DivisionByZero,
    /// `bag.reseed(n)` with `n` 0 at run time (04 ▸ 6, `rand` streams,
    /// Revision 1554): a stream at state 0 stays at 0. Like DivisionByZero,
    /// the ROM goes on, its stream left at 0; a constant 0 is
    /// D-RNG-SEED-ZERO.
    SeedZero,
    /// A `+`, `-`, `*` or `/` (or a compound form), integer or fixed point,
    /// or an integer unary `-`, whose result its type does not hold (04 ▸ 6,
    /// Rounding; rulings ▸ Fifty-second round 1; questions 399 (a) and
    /// 400): `a op b` (`-a` for [`OverflowOp::Neg`], `b` then 0) in `ty`,
    /// the one type its operands met in, raw (256ths for fixed point), and
    /// `wrapped` the value the ROM computes. Like DivisionByZero, the oracle
    /// counts it as the test failing, never as a mismatch with the ROM.
    /// Kept to plain
    /// integers so `DebugCheck`, and every `R<Val>` the walk holds, stays
    /// within its stack budget (depth.rs).
    Overflow {
        op: OverflowOp,
        ty: Scalar,
        a: i64,
        b: i64,
        wrapped: i64,
    },
    /// `abs` of a signed type's minimum (04 ▸ 6, `min`, `max`, `abs`).
    AbsOverflow(Value),
    /// An array index outside the array.
    Bounds { index: i64, len: usize },
    /// A `while … max N` that began an iteration past N (04 ▸ 4).
    LoopBound { max: u32 },
    /// A `wait n` whose count is 0 at run time (04 ▸ 4; rulings ▸
    /// Fiftieth round 2), as a constant 0 is D-WAIT-ZERO.
    WaitZero,
    /// A field read or written through a reference to an actor that is no
    /// longer live (its slot was freed or reused).
    DeadActor,
    /// A `suspend others` in a `fn` or `proc` body that would have to wait
    /// to issue, another trail's suspension being in force: the body would
    /// wait, which a callable never does (04 ▸ 4, 04 ▸ 5; question 350 (b),
    /// rulings ▸ Seventy-third round 8).
    ProcSuspendWaits,
    /// A reference to a slot reused a multiple of 256 times since it was
    /// made, which the ROM's 8-bit generation would read as live (03 ▸
    /// Actor references).
    WrappedGeneration,
    /// A drain stopped part way through a closed group's visible entries,
    /// a tear, in a group not opted in by `allow tear` (04 §7 ▸ A group
    /// over B): the ROM counts it in `tear_unallowed`, and the interpreter
    /// defines it as an error.
    UnallowedTear,
    /// A background write shaped into an entry charged `charge` against
    /// the budget B, more than one drain may spend, so the queue could
    /// never apply it (open question 453).
    WriteOverBudget { charge: u32 },
    /// An append of `bytes` that the write queue's ring has no room for
    /// while it holds nothing published, only the tick's own records, so no
    /// drain could make room and the tick would wait for ever: the ROM stops
    /// at QFull (04 §7 ▸ A full queue stalls the tick; question 549).
    QueueFull { bytes: u16 },
    /// A `text` or `center` of `glyphs` glyphs from cell (`col`, `row`)
    /// whose glyphs its layer's hardware map has no cells for: the ROM
    /// would write past the map, into the next one or out of video memory
    /// (question 465; the checker refuses the constant case, D-TEXT-OUTSIDE-MAP).
    TextOutsideMap { col: i64, row: i64, glyphs: u32 },
    /// A text, `center` or menu item of more glyphs than its layer's
    /// hardware map has `cells` (on `dmg` 32 × 32 = 1,024): outside the map
    /// from any cell, so the same debug check as [`DebugCheck::TextOutsideMap`]
    /// (question 465), raised once the text passes the map's cells, as it
    /// is rendered, rather than on its finished glyphs: a chain of stored
    /// texts each showing the one before twice renders 2^n glyphs (review
    /// rv118 F2), so its whole count is never known.
    TextPastMap { col: i64, row: i64, cells: u32 },
    /// A `blit` of a picture `width` by `height` tiles from cell (`col`,
    /// `row`) that runs past the first hardware map's right or bottom edge:
    /// a row crossing the last column would run on into the next map row,
    /// and rows past the last row into the next map or out of video memory
    /// (question 573 (a); the checker refuses the constant case,
    /// D-BLIT-OUTSIDE-MAP).
    BlitOutsideMap {
        col: i64,
        row: i64,
        width: u16,
        height: u16,
    },
    /// A draw on the fixed layer (a `text`, a `menu`'s, a `say`'s) that
    /// reaches `row`, its first or one it runs on into, in none of the rows
    /// the scene declares, which the fixed layer does not show (rulings ▸
    /// Ninety-second round 6, question 579 (b)); a scene with no fixed layer
    /// declares none (leaf o3jjsG). The checker refuses the constant case in
    /// a scene's own bodies, D-FIXED-ROW-UNDECLARED.
    FixedRowUndeclared { row: i64 },
    /// A stored text whose holes reach its own place again while it is
    /// shown, which would show without end (rulings ▸ Ninety-second round
    /// 2, question 597 (2)).
    TextShowsItself,
    /// A stored text shown within stored texts more than `limit` deep (8,
    /// ldh-tables `MAX_TEXT_DEPTH`), the language's limit (rulings ▸
    /// Hundred-seventeenth round 3; review rv185 F1): the outermost stored
    /// text shown is the first level, and each text place a hole names,
    /// read when shown, one more. The ROM shows 8 levels and nothing past
    /// them (textstore.asm ▸ TEXT_DEPTH), a debug-check divergence.
    TextTooDeep { limit: u8 },
    /// A stored template whose holes copy more glyphs from locals and
    /// parameters than its layer's hardware map has `cells` (on `dmg`
    /// 1,024): a text place's glyph buffer holds at most what a text drawn
    /// whole can show (rulings ▸ Ninety-third round 1, question 603 (a);
    /// text_copies.rs).
    TextTooLong { cells: u32 },
    /// A text drawn whole (`text … at`, `center`, a menu item, a say's
    /// line) of more than `limit` glyphs, the language's limit (rulings ▸
    /// Hundred-eleventh round 2, question 862 (b); 04 §7): the ROM draws
    /// a text through one queued write from a buffer of that many.
    DrawnTooLong { glyphs: u32, limit: u32 },
    /// A `say` or `dialog` whose text shows more than `limit` glyphs, the
    /// limit for a text drawn whole (128; rulings ▸ Hundred-sixteenth round
    /// 1, question 920 (a), which lowered it from the map's 1,024 cells of
    /// question 604 (a)), the most the ROM's say buffer holds; the checker
    /// refuses the known-width case, D-TEXT-TOO-LONG. Raised as the text
    /// renders, one glyph past the limit, so a chain of stored texts each
    /// showing the one before twice is never rendered whole.
    SayTooLong { limit: u32 },
    /// A scene's field read while another scene runs, through a stored
    /// template's hole or a call the checker cannot follow, which
    /// D-SCENE-NOT-CURRENT refuses where it sees it (03 ▸ Naming a scene's
    /// field, Revisions 206 and 208).
    SceneNotCurrent,
    /// A std.sound call (`call`, its proc's name) that acts on a voice
    /// the scene running does not declare in its `voices` (04 §7a ▸ A call
    /// on a voice the scene does not own; D-VOICE-NOT-OWNED). The ROM does
    /// not check.
    VoiceNotOwned {
        scene: Box<str>,
        voice: ldh_ir::ast::Voice,
        call: &'static str,
    },
    /// A `settile` on an `edits N` map that would log a cell past the
    /// log's `capacity` N, D-MAP-EDITS-OVERFLOW at run time (04 §7 ▸
    /// Logic-readable maps; 05 ▸ Camera and streaming: reported, never
    /// silent). The ROM's log has no room for it.
    MapEditsOverflow { map: Box<str>, capacity: u16 },
    /// The camera showed map line `line` on `axis` (a column on x, a row
    /// on y) before the camera streamer's writes of it had all landed:
    /// the camera moved faster than B streams, past the ring's lead (04 §7
    /// ▸ Camera's run-time check of the camera's speed; question 729 (b),
    /// rulings ▸ Ninety-ninth round 2). Not a tear, so `allow tear` does
    /// not excuse it.
    CameraTooFast {
        axis: ldh_target::stream::Axis,
        line: u16,
    },
    /// A canvas built-in given an ink outside 0 to 3 (04 §7 ▸ Canvases ▸
    /// Drawing).
    CanvasInk { ink: i64 },
    /// `extent` given a step other than 1 or −1 (04 §7 ▸ Canvases ▸
    /// Reading is strict).
    CanvasStep { step: i64 },
}

/// The operator of a [`DebugCheck::Overflow`], compound forms included
/// (`hp -= d` overflows as `-`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowOp {
    Add,
    Sub,
    Mul,
    Div,
    /// Unary `-`.
    Neg,
}

impl OverflowOp {
    /// The operator as written.
    pub const fn symbol(self) -> &'static str {
        match self {
            OverflowOp::Add => "+",
            OverflowOp::Sub | OverflowOp::Neg => "-",
            OverflowOp::Mul => "*",
            OverflowOp::Div => "/",
        }
    }
}

/// A construct the interpreter does not run (yet), or a fact the checked
/// program does not record (a checker gap): the run stops with this rather
/// than guess.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// What is missing, in a few words: a bare phrase ("this statement",
    /// "a read of this name"), which the message wraps in "the interpreter
    /// does not run … yet", so it says no "yet" of its own; one of
    /// [`CHECKER_DEFECTS`] in "the interpreter stopped at …".
    pub what: &'static str,
    /// The source text it was met at, when there is one.
    pub at: String,
}

impl Unsupported {
    pub fn new(what: &'static str, at: impl Into<String>) -> Self {
        Unsupported {
            what,
            at: at.into(),
        }
    }

    /// Whether the stop is one of [`CHECKER_DEFECTS`]: ldh check accepted
    /// what it refuses, which no later interpreter will run either.
    pub fn is_checker_defect(&self) -> bool {
        CHECKER_DEFECTS.contains(&self.what)
    }
}

/// The stops only a program ldh check should have refused reaches: a
/// checker defect (each says so), never a construct not built yet.
pub const CHECKER_DEFECTS: [&str; 6] = [
    OPTIONAL_VALUE,
    NO_RETURN,
    crate::task::INOUT_IN_TASK,
    crate::value::HOLDS_ITSELF,
    crate::value::MISTYPED,
    crate::cut::BODY_WAITS,
];

/// What [`Unsupported`] names for an optional value where a plain one is
/// needed: an operand of arithmetic, a bitwise operator, a shift or an
/// ordering. The checker refuses every such use of a chain's value
/// (D-OPTIONAL-RESULT; the optional-chaining design ▸ P3, P11), so only an
/// unchecked tree reaches it, present or not: a checker defect.
pub const OPTIONAL_VALUE: &str =
    "an optional value where a plain one is needed, which ldh check refuses (a checker defect)";

/// What [`Unsupported`] names for a call of a `fn`, `proc` or `task` with a
/// result whose body reached its end without `return`. D-NO-RETURN refuses
/// every such body, a call that may stop the trail excusing none (question
/// 983 (b)), so only an unchecked tree gets here.
pub const NO_RETURN: &str = "a callable with a result reaching its end without return, which D-NO-RETURN refuses (a checker defect)";

/// What [`Unsupported`] names for a program `ldh check` refuses: its typed
/// AST's verdict is Refused, and it may hold an Error node wherever typing
/// failed, so the interpreter runs none of it (design part 12 ▸ The typed
/// AST, Revision 65).
pub const REFUSED: &str = "a program ldh check refuses, which the interpreter does not run";

/// A program the interpreter cannot run to the end without guessing or
/// exhausting the host: an input the checker should refuse and does not
/// yet (leaf 1RMWGH), or one of the interpreter's own bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// `every 0`, which has no period.
    EveryZero,
    /// `wait n` with a negative `n`.
    NegativeWait,
    /// An operation on literals alone whose exact value is past 64 bits.
    LiteralOverflow,
    /// A tick that ran past the runaway guard (exec.rs ▸ STEPS_PER_TICK),
    /// some 200 frames of the ROM's fastest statements: a loop or `emit`
    /// cycle the checker should refuse.
    StepBudget,
    /// A test's own statements between two ticks (a call, a `set`, a
    /// condition polled) ran past the step budget, which they get afresh
    /// apart from the ticks' (review rv72).
    TestStepBudget,
    /// A `wait n` or `every n` whose count is past 4,294,967,295, the
    /// largest count of ticks (the tick counter's range).
    CountTooLarge,
    /// Expressions or calls nested deeper than the interpreter's stack is
    /// sized for (depth.rs ▸ MAX_DEPTH), or a type nested past depth.rs ▸
    /// MAX_NESTING, stopped before power-on.
    Depth,
    /// A top-level constant whose value depends on itself, directly or
    /// through a `fn` it calls (consts.rs).
    ConstantCycle,
}

/// Why a run stopped before its last tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// A debug check fired in `tick`.
    Debug {
        tick: u32,
        check: DebugCheck,
    },
    /// A debug check fired in a test's own statements, between ticks:
    /// `tick` is the next tick, not yet run (review rv72).
    TestDebug {
        tick: u32,
        check: DebugCheck,
    },
    /// A limit was reached in `tick`, at the source text `at`.
    Limit {
        tick: u32,
        limit: Limit,
        at: String,
    },
    Unsupported(Unsupported),
    /// A poke names no field the program has.
    BadPoke(String),
    /// A key script holds two opposing directions at once, which phase 1
    /// reads as neither (D-KEYS-OPPOSING, 04 §3): from a `--keys` script
    /// before the run, or from a test's `press` and `hold` at the tick it
    /// would run.
    KeysOpposing {
        tick: u32,
        a: ldh_ir::Button,
        b: ldh_ir::Button,
    },
    /// The run was asked to start in a scene the program does not declare.
    UnknownScene {
        given: String,
        scenes: Vec<String>,
    },
    /// A test's `sav "path"` loaded no save (07 ▸ `ldh test`): `path` as
    /// the string's value, and why.
    Sav {
        path: String,
        problem: SavProblem,
    },
}

/// Why a test's `sav` loaded no save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavProblem {
    /// The host could not read the file: its own words, which name the
    /// path it resolved.
    Unreadable(String),
    /// The file's bytes are not the game's save RAM's (`game { sram: … }`),
    /// as a `.sav` of the cartridge's RAM is.
    Size { bytes: usize, sram: u32 },
    /// The game declares no save RAM, so its cartridge has none to load.
    NoSaveRam,
}

impl RunError {
    /// Whether a tick or a test's statements ran past the step budget:
    /// the reproducible exhaustion (07 ▸ Verbs, `budget_exhausted`).
    pub fn is_step_budget(&self) -> bool {
        matches!(
            self,
            RunError::Limit {
                limit: Limit::StepBudget | Limit::TestStepBudget,
                ..
            }
        )
    }

    /// The debug check that stopped the run, in a tick or in a test's own
    /// statements.
    pub fn debug_check(&self) -> Option<&DebugCheck> {
        match self {
            RunError::Debug { check, .. } | RunError::TestDebug { check, .. } => Some(check),
            _ => None,
        }
    }
}

impl From<Unsupported> for RunError {
    fn from(u: Unsupported) -> Self {
        RunError::Unsupported(u)
    }
}

/// An error inside a tick, before the tick number is attached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    Check(DebugCheck),
    Limit(Limit, String),
    Unsupported(Unsupported),
    /// A `fn` or `proc` called in an expression at `at` stopped its
    /// caller's trail (`goto`, the owner's `kill`, an `emit` that killed
    /// it). Not an error: it unwinds the expression to the statement,
    /// whose `run` stops the trail there (question 352). Where no trail is
    /// running (a field default, a guard), it ends as the Unsupported
    /// `outside_trail` gives, which the checker means no program to meet:
    /// a guard's proc is D-PROC-IN-EXPRESSION, and a default's `goto`
    /// D-DEFAULT-NEEDS-TRAIL (question 952 (a)).
    Stopped(String),
    /// A read reached constant `g`, whose evaluation faulted before the
    /// run (consts.rs ▸ every_constant): the reader faults too, but the
    /// cause is `g`'s, reported once, at `g`. No run reads one, since a
    /// constant's fault stops the run before tick 0.
    ConstantFailed(ldh_ir::ast::GlobalId),
}

impl From<DebugCheck> for Fault {
    fn from(c: DebugCheck) -> Self {
        Fault::Check(c)
    }
}

impl From<Unsupported> for Fault {
    fn from(u: Unsupported) -> Self {
        Fault::Unsupported(u)
    }
}

impl Fault {
    pub(crate) fn at_tick(self, tick: u32) -> RunError {
        match self {
            Fault::Check(check) => RunError::Debug { tick, check },
            Fault::Limit(limit, at) => RunError::Limit { tick, limit, at },
            Fault::Unsupported(u) => RunError::Unsupported(u),
            Fault::Stopped(at) => RunError::Unsupported(stops_outside_a_trail(at)),
            Fault::ConstantFailed(_) => {
                RunError::Unsupported(Unsupported::new(FAILED_CONSTANT, ""))
            }
        }
    }

    /// This fault, met where no trail can stop: a `Stopped` becomes the
    /// Unsupported it was before question 352, so it never reaches the
    /// `run` of a trail it does not belong to (a spawner's, an emitter's).
    pub(crate) fn outside_trail(self) -> Fault {
        match self {
            Fault::Stopped(at) => Fault::Unsupported(stops_outside_a_trail(at)),
            f => f,
        }
    }

    pub(crate) fn limit(limit: Limit, at: &str) -> Fault {
        Fault::Limit(limit, at.to_owned())
    }

    /// An arithmetic error from ldh-tables: a debug check where 04 makes it
    /// one, otherwise a combination the checker should have refused.
    pub(crate) fn arith(e: ArithError, at: &str) -> Fault {
        match e {
            ArithError::DivisionByZero => Fault::Check(DebugCheck::DivisionByZero),
            _ => Fault::Unsupported(Unsupported::new("operands the checker should refuse", at)),
        }
    }
}

/// What [`Unsupported`] names for a read of a constant whose evaluation
/// faulted, which no run reaches (the run stops on the constant first).
pub(crate) const FAILED_CONSTANT: &str = "a read of a constant that could not be computed";

fn stops_outside_a_trail(at: String) -> Unsupported {
    Unsupported::new("a call in an expression that stops its trail", at)
}

pub(crate) type R<T> = Result<T, Fault>;
