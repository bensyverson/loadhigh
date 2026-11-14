//! The two inferences that stay (design part 12 ▸ Inference that stays),
//! through the elaborator's one entry point: a literal-only local's type
//! from a forward scan of its body (03:94), and each event's payload types
//! from its `emit`s (04:30), over whole programs (debug_program.rs). The
//! program's globals are core_elab_stmts.rs's: `x: u8`, `w: u16`, `f: fx`,
//! `ok: bool`.

use crate::core_elab_stmts::{probe, refused, typed};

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

const ON_EV: &str = "actor H 8x8 {\n  on Ev(v) { w = v }\n  loop { yield }\n}\n";

#[test]
fn pin_a_payload_is_the_type_of_its_first_typed_emit() {
    has(
        &typed(&format!(
            "{ON_EV}proc e() {{\n  emit Ev(1)\n  emit Ev(w)\n}}"
        )),
        "event Ev(u16)",
    );
}

#[test]
fn a_literal_only_payload_takes_the_smallest_type_holding_its_literals() {
    has(
        &typed(&format!("{ON_EV}proc e() {{\n  emit Ev(1)\n}}")),
        "event Ev(u8)",
    );
    has(
        &typed(&format!(
            "{ON_EV}proc e() {{\n  emit Ev(1)\n  emit Ev(300)\n}}"
        )),
        "event Ev(u16)",
    );
    has(
        &typed(
            "actor H 8x8 {\n  on Ev(v) { f = v }\n  loop { yield }\n}\nproc e() {\n  emit Ev(1.5)\n}",
        ),
        "event Ev(fx)",
    );
}

#[test]
fn a_literal_only_payload_is_judged_where_its_binder_is_used() {
    // 04 Revision 98: with `emit Ev(300)` alone, `on Ev(v) { x = v }` is
    // D-NARROWING into the u8.
    let d = refused(
        "actor H 8x8 {\n  on Ev(v) { x = v }\n  loop { yield }\n}\nproc e() {\n  emit Ev(300)\n}",
    );
    assert!(d.starts_with("D-NARROWING"), "{d}");
}

#[test]
fn each_value_position_is_typed_on_its_own() {
    let t = typed(
        "actor H 8x8 {\n  on Ev(a, b) {\n    x = a\n    w = b\n  }\n  loop { yield }\n}\nproc e() {\n  emit Ev(1, w)\n}",
    );
    has(&t, "event Ev(u8, u16)");
}

#[test]
fn pin_a_relayed_binder_carries_its_events_type() {
    let t = typed(&format!(
        "{ON_EV}actor R 8x8 {{\n  on A(a) {{ emit Ev(a) }}\n  loop {{ yield }}\n}}\nproc e() {{\n  emit A(w)\n}}"
    ));
    has(&t, "event A(u16)");
    has(&t, "event Ev(u16)");
}

#[test]
fn a_relayed_literal_only_payload_carries_its_literal_type() {
    let t = typed(&format!(
        "{ON_EV}actor R 8x8 {{\n  on A(a) {{ emit Ev(a) }}\n  loop {{ yield }}\n}}\nproc e() {{\n  emit A(300)\n}}"
    ));
    has(&t, "event A(u16)");
    has(&t, "event Ev(u16)");
}

#[test]
fn pin_a_cycle_of_relays_with_one_typed_emit_types_every_binder() {
    let t = typed(
        "scene S {\n  on A(a) {\n    yield\n    emit B(a)\n  }\n  on B(b) {\n    yield\n    emit A(b)\n  }\n  loop { yield }\n}\nproc e() {\n  emit A(w)\n}",
    );
    has(&t, "event A(u16)");
    has(&t, "event B(u16)");
}
