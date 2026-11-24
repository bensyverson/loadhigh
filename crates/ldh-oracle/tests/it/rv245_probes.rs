//! Review rv245's probes of 416f4d86: an asset-handle place no
//! initializer reaches starts as the first asset of its own kind "on both
//! executors, as the ROM's zero byte indexes it" (04 Revision 1370). A
//! `sfx` handle's byte is its sound's number counted from 1 (ldh-lower
//! sfx_handles.rs ▸ number), so its zero byte names no sound. Built
//! through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{agrees_or_is_refused, ticks};

const ZERO_SFX: &str = r#"game ZeroSfx { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
record R { s: sfx }
var r: R
scene S {
  wait 1
  let s = r.s
  play s
  loop { yield }
}
start S
"#;

/// A record field of type `sfx` with no default, played: the interpreter
/// plays its first sound; the ROM must play the same, or the lowering
/// refuse the program by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv245_a_zero_sfx_handle_plays_alike() {
    agrees_or_is_refused("zero-sfx", ZERO_SFX, &ticks(12), "sfx");
}

const ZERO_SFX_ARRAY: &str = r#"game ZeroSfxs { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
var ss: sfx[2]
scene S {
  wait 1
  let s = ss[1]
  play s
  loop { yield }
}
start S
"#;

/// F4: the interpreter played `blip` at tick 2; the ROM plays nothing,
/// its zero byte naming no sound. Fixed (leaf `dLvb8C`): a zero `sfx` is
/// no sound on both.
#[test]
fn rv245_a_zero_sfx_array_element_plays_alike() {
    agrees_or_is_refused("zero-sfxs", ZERO_SFX_ARRAY, &ticks(12), "sfx");
}
