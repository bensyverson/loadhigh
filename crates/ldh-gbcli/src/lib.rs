//! Runs `gbcli serve` and speaks its protocol, in the protocol crate's own
//! types (07 ▸ How `ldh` talks to gbcli): the process, the bound on every
//! wait for it, and the request and response framing. `ldh` never defines
//! a twin of a gbcli wire type. The `dmg` target's harness (`ldh-oracle`)
//! and its converter (`ldh-assets`) both reach gbcli through it (rulings ▸
//! Eighty-eighth round 18), and so does `ldh measure` ([`measure`]: each
//! tick's cycles on a running ROM, folded into the worst tick per scene).
//!
//! A host crate: one of the four that may touch files, gbcli and the clock
//! (design part 07 ▸ Portability).

mod build;
mod error;
pub mod measure;
mod serve;

pub use build::{BuildError, build_asm, build_asm_with};
pub use error::{FoundProtocol, HarnessError, check_protocol};
pub use serve::{Serve, build_deadline, build_sources};
