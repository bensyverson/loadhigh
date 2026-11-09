//! The arithmetic primitives (fx and px multiply, `as`, division), SIN, ATAN
//! and rand, and the line-breaking classes: one source for both executors
//! (04 ▸ 6 is the definition; 07 ▸ Rust workspace).
//!
//! Values are raw: a [`Value`] holds its type's two's-complement bits read
//! signed for a signed type, `fx` and `px` in 256ths.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod arith;
mod convert;
mod linebreak;
mod literal;
mod rand;
mod scalar;
mod trig;

pub use arith::{ArithError, BinOp, SatOp, binop, common, compound, max, min, saturating};
pub use convert::{Narrowing, ceil, checked_as, convert, floor, neg, round, shl, shr};
pub use linebreak::{BreakClass, break_class};
pub use literal::{Literal, LiteralError, fixed_literal};
pub use rand::{DEFAULT_SEED, RandStream, xorshift16};
pub use scalar::{SCALARS, Scalar, UnknownScalar, Value};
pub use trig::{ATAN, Aim, BadDirs, SIN, SinTable, aim, atan2_byte, sin_index};
