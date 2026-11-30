//! The typed AST, the LIR types and the trace types. The typed AST
//! ([`ast`], design part 12) is what the checker produces and both
//! executors read. The trace types are a trace record, a case's inputs and
//! the layout map, each one struct that both sides of the serialization
//! seam import (the interpreter and `ldh trace` write traces; the oracle
//! reads them and the layout). The LIR types ([`lir`], design part 06 ▸
//! LIR) are what `ldh-lower` makes and `ldh-gb` reads.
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

mod address;
pub mod animtiles;
pub mod ast;
pub mod canvas;
mod input;
mod json;
mod layout;
pub mod lir;
mod ordered;
pub mod reach;
pub mod sav;
pub mod say_boxes;
pub mod spawns;
pub mod tile_slots;
mod trace;
mod unique;

pub use address::{Address, AddressBase, BadAddress};
pub use input::{Button, Input, KeyChange, Opposing, Poke, PokeGroup, opposing_pairs};
pub use json::JsonError;
pub use layout::{
    BadFieldType, CanvasSpec, DisplayField, DisplayRead, FieldSpec, FieldType, FieldWhen, Layout,
    LayoutItem, SCENE_STARTS, ScopedScenes, SoundWriter, TrailAddresses,
};
pub use ordered::OrderedMap;
pub use trace::{
    ActorRecord, Backlog, BandLine, Budget, Camera, CanvasRecord, Display, Fade, FadePhase,
    FieldWrite, Measured, MusicRecord, MusicState, RawValue, SpriteLook, Stream, TraceRecord,
};
