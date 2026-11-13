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

/// The typed AST of a program whose only diagnostics are W-WIDENED-LOCAL,
/// and those diagnostics.
#[track_caller]
fn widened(src: &str) -> (String, Vec<String>) {
    let p = probe(&format!("var s: i8 = 0\n{src}"));
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert!(
        p.diags.iter().all(|d| d.starts_with("W-WIDENED-LOCAL")),
        "{:?}",
        p.diags
    );
    let t = p
        .program
        .unwrap_or_else(|| panic!("no typed AST: {:?}\n{src}", p.earlier));
    (t, p.diags)
}

fn widened_body(stmts: &str) -> (String, Vec<String>) {
    widened(&format!("proc go() {{\n{stmts}\n}}"))
}

// ---- literal-only locals (03:94) ---------------------------------------------

#[test]
fn pin_a_literal_local_takes_its_literals_own_type() {
    has(&body("  var k = 0\n  k = 1"), "var k: u8 = 0u8");
    has(&body("  var d = -1\n  d = 0"), "var d: i8 = -1i8");
    has(&body("  var b = 300\n  b = 1"), "var b: u16 = 300u16");
}

#[test]
fn a_wider_literal_assigned_later_types_it_from_its_declaration() {
    let t = body("  var k = 0\n  k = 300");
    has(&t, "var k: u16 = 0u16");
    has(&t, "k = 300u16");
    has(&body("  var k = 0\n  k = -1"), "var k: i8 = 0i8");
}

#[test]
fn a_use_after_the_wider_literal_is_judged_at_that_type() {
    let d = refused("proc go() {\n  var k = 0\n  k = 300\n  x = k\n}");
    assert!(d.starts_with("D-NARROWING"), "{d}");
}

#[test]
fn a_step_keeps_the_literals_type_unless_its_literal_needs_more() {
    has(&body("  var k = 0\n  k = k - 1"), "var k: u8 = 0u8");
    has(&body("  var k = 0\n  k = k + 300"), "var k: u16 = 0u16");
    has(&body("  var k = 0\n  k -= 1"), "var k: u8 = 0u8");
    has(&body("  var k = 0\n  k += 300"), "var k: u16 = 0u16");
}

#[test]
fn a_typed_assignment_promotes_the_local_to_hold_it_and_its_literals() {
    let (t, d) = widened_body("  var c = 0\n  c = w");
    has(&t, "var c: u16 = 0u16");
    assert_eq!(
        d,
        [
            "W-WIDENED-LOCAL [c] c is inferred as u16, not the u8 its literals give, because of c = w at :8 | write the type: var c: u16 = 0 (ldh fix writes it)"
        ]
    );
    has(
        &widened_body("  var d = 200\n  d = s").0,
        "var d: i16 = 200i16",
    );
    // A compound assignment of another value is held to the local's type.
    has(&body("  var k = 0\n  k += x"), "var k: u8 = 0u8");
}

#[test]
fn a_typed_assignment_reading_another_promoted_local_sees_its_type() {
    let (t, _) = widened_body("  var a = 0\n  var b = 0\n  a = w\n  b = a");
    has(&t, "var a: u16 = 0u16");
    has(&t, "var b: u16 = 0u16");
}

#[test]
fn an_inout_argument_promotes_the_local_as_an_assignment_does() {
    let (t, d) = widened(
        "proc twice(inout n: u16) {\n  n = n * 2\n}\nproc go() {\n  var e = 0\n  twice(&e)\n}",
    );
    has(&t, "var e: u16 = 0u16");
    assert!(d[0].contains("because of passing &e to twice"), "{d:?}");
}

#[test]
fn a_use_before_the_widening_write_needs_the_type_written() {
    let p = probe("proc go() {\n  var c = 0\n  x = c\n  c = w\n}");
    assert!(p.program.is_none());
    assert_eq!(
        p.diags,
        [
            "D-ANNOTATION-NEEDED [c] the type of c is not known here: c is used before c = w makes it u16 | write the type: var c: u16 = 0"
        ]
    );
}

#[test]
fn a_fixed_point_local_takes_fx_or_px() {
    has(&body("  var q = 1.5\n  q = 2.0"), "var q: fx = 1.5fx");
    has(&body("  var q = 200.0\n  q = 1.0"), "var q: px = 200.0px");
    has(&body("  var q = 1.5\n  q = 200.0"), "var q: px = 1.5px");
}

#[test]
fn rand_of_two_literals_types_its_local_as_its_bounds_do() {
    let p = probe("proc go() {\n  let r = rand(0, 1)\n  x = r\n}");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    has(p.program.as_deref().unwrap_or(""), "let r: u8 = rand(");
}

#[test]
fn a_write_promotes_only_the_local_its_name_means_there() {
    let t =
        body("  if ok {\n    var k = 0\n    k = 300\n  } else {\n    var k = 0\n    k = 1\n  }");
    has(&t, "var k: u16 = 0u16");
    has(&t, "var k: u8 = 0u8");
}

#[test]
fn a_handlers_local_and_the_scripts_are_apart() {
    let t = typed(
        "actor A 8x8 {\n  on press a {\n    var k = 0\n    k = 300\n  }\n  var k = 0\n  k = 1\n  loop { yield }\n}",
    );
    has(&t, "var k: u16 = 0u16");
    has(&t, "var k: u8 = 0u8");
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

#[test]
fn a_promoted_literal_local_types_the_payload() {
    let t = typed(&format!(
        "{ON_EV}proc e() {{\n  var n = 0\n  n = 300\n  emit Ev(n)\n}}"
    ));
    has(&t, "event Ev(u16)");
}
