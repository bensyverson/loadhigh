//! What stops a run: a debug check (04 ▸ 6, 04 ▸ 4; `ldh run` exits 1 on
//! one), or a construct this interpreter does not run yet.

use ldh_tables::{ArithError, Narrowing, Value};

/// A debug check that fired: the program did something 04 makes an
/// interpreter error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugCheck {
    /// A checked `as`, or a compound assignment's right operand, whose
    /// value the target type cannot hold (04 ▸ 6, `as` and compound
    /// assignment).
    Narrowing(Narrowing),
    /// `as` from an integer to an enum with no member of that index (04 ▸
    /// 6, `as` to an enum).
    EnumRange { value: i64, members: usize },
    /// Integer or fixed-point `/` or `%` by zero (04 ▸ 6, integer `/`).
    DivisionByZero,
    /// `abs` of a signed type's minimum (04 ▸ 6, `min`, `max`, `abs`).
    AbsOverflow(Value),
    /// An array index outside the array.
    Bounds { index: i64, len: usize },
    /// A `while … max N` that began an iteration past N (04 ▸ 4).
    LoopBound { max: u32 },
    /// A field read or written through a reference to an actor that is no
    /// longer live (its slot was freed or reused).
    DeadActor,
}

/// A construct the interpreter does not run (yet), or a fact the checked
/// program does not record (a checker gap): the run stops with this rather
/// than guess.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported {
    /// What is missing, in a few words.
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
}

/// Why a run stopped before its last tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// A debug check fired in `tick`.
    Debug {
        tick: u32,
        check: DebugCheck,
    },
    Unsupported(Unsupported),
    /// A poke names no field the program has.
    BadPoke(String),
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
    Unsupported(Unsupported),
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
            Fault::Unsupported(u) => RunError::Unsupported(u),
        }
    }

    /// An arithmetic error from ldh-tables: a debug check where 04 makes it
    /// one, otherwise a combination the checker should have refused.
    pub(crate) fn arith(e: ArithError, at: &str) -> Fault {
        match e {
            ArithError::DivisionByZero => Fault::Check(DebugCheck::DivisionByZero),
            ArithError::Narrowing(n) => Fault::Check(DebugCheck::Narrowing(n)),
            _ => Fault::Unsupported(Unsupported::new("operands the checker should refuse", at)),
        }
    }
}

pub(crate) type R<T> = Result<T, Fault>;
