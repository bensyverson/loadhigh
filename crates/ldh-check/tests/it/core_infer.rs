//! The two inferences that stay (design part 12 ▸ Inference that stays),
//! through the elaborator's one entry point: a literal-only local's type
//! from a forward scan of its body (03:94), and each event's payload types
//! from its `emit`s (04:30), over whole programs (debug_program.rs). The
//! program's globals are core_elab_stmts.rs's: `x: u8`, `w: u16`, `f: fx`,
//! `ok: bool`.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use crate::core_elab_stmts::{probe, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "no {want:?} in:\n{t}");
}

fn body(stmts: &str) -> String {
    typed(&format!("var s: i8 = 0\nproc go() {{\n{stmts}\n}}"))
}

// ---- literal-only locals (03:94) ---------------------------------------------

#[test]
fn pin_a_literal_local_takes_its_literals_own_type() {
    has(&body("  var k = 0\n  k = 1"), "var k: u8 = 0u8");
    has(&body("  var d = -1\n  d = 0"), "var d: i8 = -1i8");
    has(&body("  var b = 300\n  b = 1"), "var b: u16 = 300u16");
}

#[test]
fn a_step_keeps_the_literals_type() {
    has(&body("  var k = 0\n  k = k - 1"), "var k: u8 = 0u8");
    has(&body("  var k = 0\n  k -= 1"), "var k: u8 = 0u8");
}

#[test]
fn a_fixed_point_local_takes_fx_or_px() {
    has(&body("  var q = 1.5\n  q = 2.0"), "var q: fx = 1.5fx");
    has(&body("  var q = 200.0\n  q = 1.0"), "var q: px = 200.0px");
}

#[test]
fn rand_of_two_literals_types_its_local_as_its_bounds_do() {
    let p = probe("proc go() {\n  let r = rand(0, 1)\n  x = r\n}");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    has(p.program.as_deref().unwrap_or(""), "let r: u8 = rand(");
}

// ---- event payloads (04:30) --------------------------------------------------
