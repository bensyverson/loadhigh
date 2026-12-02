//! The player's loop, host-free: a host feeds it buttons and a clock and
//! takes frames back, so the native window and a wasm binding share one key
//! map, one pacing rule and one framebuffer-to-pixels conversion
//! (design part 07 ▸ Portability).
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock; the host owns the clock and hands elapsed time in.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod audio;
mod keys;
mod live;
mod music;
mod pacing;
mod pad;
mod pixels;
mod player;

pub use audio::{Audio, DEFAULT_SAMPLE_RATE, MAX_SAMPLE_RATE, MIN_SAMPLE_RATE};
pub use keys::{KEY_MAP, Key};
pub use live::Live;
pub use pacing::{CYCLES_PER_FRAME, CYCLES_PER_SECOND, MAX_CATCH_UP, Pacer};
pub use pad::{Pad, button_mask, buttons_of};
pub use pixels::{SCREEN_HEIGHT, SCREEN_WIDTH, argb, rgba, shade_gray};
pub use player::Player;
