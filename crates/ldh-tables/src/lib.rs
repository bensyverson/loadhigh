//! The arithmetic primitives (fx and px multiply, `as`, division, bitwise),
//! SIN, ATAN and rand, and line breaking: one source for both executors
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
mod decimal;
mod linebreak;
mod literal;
pub mod one_type;
mod rand;
mod scalar;
mod trig;
mod wrap;

pub use arith::{ArithError, BinOp, SatOp};
pub use convert::{Narrowing, bit_not, ceil, checked_as, convert, floor, neg, round, shl, shr};
/// The most glyphs a text drawn whole may show (rulings ▸ Hundred-eleventh
/// round 2, question 862 (b); 04 §7): the ROM's one queued write from
/// `wTextBuf`, one entry of the drain's copier. One source for both
/// executors.
pub const MAX_TEXT_GLYPHS: u16 = 128;
/// The most levels a shown text may nest, the outermost stored text shown
/// the first and each text place its holes name, read when shown, one more
/// (rulings ▸ Hundred-seventeenth round 3; 04 §7): the ROM's TEXT_DEPTH
/// (ldh-gb textstore.asm), which ldh-oracle's
/// rv185_probes.rs ▸ rv185_the_roms_text_depth_is_the_languages_limit
/// holds to this.
pub const MAX_TEXT_DEPTH: u8 = 8;
/// The most ticks in a row a stream, a seamless change's tileset set or the
/// sprites' parts, may queue nothing while something waits; the tick after
/// them starts with a frame that lands some of it (04 §7 ▸ Sprite parts,
/// Revision 2000; ▸ Tile data under `seamless`, Revision 2072). It bounds how
/// long `loading` and `pending` can read true, on both executors.
pub const STREAM_STARVE_TICKS: u8 = 4;

pub use decimal::{MAX_DECIMALS, fixed_places, fixed_shortest, shortest_places};
pub use linebreak::{BreakClass, Gap, PAIR_CLASSES, PAIR_TABLE, break_allowed, break_class};
pub use literal::{Literal, LiteralError, fixed_literal};
pub use rand::{DEFAULT_SEED, RandStream, ZeroSeed, xorshift16};
pub use scalar::{SCALARS, Scalar, UnknownScalar, Value};
pub use trig::{
    ATAN, Aim, BadDirs, SIN, SinTable, aim, angle_of, atan2_byte, rotated, sin_index, whole_offset,
};
pub use wrap::{Line, LineEnd, Opportunity, next_line, opportunities, wrap};
