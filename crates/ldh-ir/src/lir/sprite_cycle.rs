//! A scene's `sprites cycle` as lowered (04 §7 ▸ Sprites; 05-kernel-shmup
//! ▸ Sprite cycling): which slot groups phase 6 places first and which take
//! turns, by their ordinals, and the rule's step, which the interpreter's
//! cycle (ldh-interp cycle.rs) reads from here too.

use serde::{Deserialize, Serialize};

/// The largest step the rule takes: D ≤ 8 keeps spec H6's condition
/// (05-kernel-shmup ▸ Sprite cycling).
const STEP_MAX: usize = 8;

/// D for a walk of `q` ordinals: the largest step of 8 or less that
/// shares no factor with Q, so the anchor visits every ordinal (1 for an
/// empty walk). scripts/sprite_cycle_sim.py ▸ `step_for`.
pub fn cycle_step(q: usize) -> usize {
    (1..=STEP_MAX).rev().find(|&d| gcd(d, q) == 1).unwrap_or(1)
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// One scene's cycle: its walk's kept groups and cycled groups, Q and D.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteCycle {
    /// The groups of the kept kinds the scene holds ([`super::Program::groups`]
    /// indices), in walk order: placed first, in slot order.
    pub kept: Vec<usize>,
    /// The cycled groups in walk order, each with its first ordinal: the
    /// groups the scene holds of the kinds that declare a sprite and are
    /// not kept, their slots numbered in turn from 0.
    pub cycled: Vec<(usize, u16)>,
    /// Q, the ordinals, and D, the step ([`cycle_step`]).
    pub ordinals: u16,
    pub step: u8,
}
