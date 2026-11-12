//! The elaborator's `place(p)` (design part 12 ▸ Typing, judge 3), calls
//! of `fn`s and `proc`s with `&p` arguments, ring methods, and names read
//! in an owner's body, over a body probe (core_lang/elab/debug.rs ▸
//! probe_body): the statements of `fn probe` or `proc probe`, each
//! assignment's place and each call statement elaborated, or the default
//! of an owner's field `probe`.

use ldh_check::core_lang::debug::{Probe, probe_body};

const DECLS: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
}
protocol Hp { let hp: u8 }
actor Walker: Hp 8x8 {
  hp: u8 = 3
  wait 1
}
var foes: u8[4] = [0, 0, 0, 0]
var g: u8 = 0
var big: u16 = 0
var row: foe_kinds.Row = .SLIME
var q: ring<u8, 4> = []
let LIMIT: u8 = 9
proc bump8(inout x: u8) { x += 1 }
fn twice(n: u8, k: u8 = 2) -> u16 { return n as u16 * k as u16 }
";

fn body(src: &str) -> Probe {
    let src = format!("{DECLS}{src}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    probe_body(&parses)
}

/// The body's last result, asserting no diagnostic and no defect.
fn clean(src: &str) -> String {
    let p = body(src);
    assert!(p.diags.is_empty(), "{src}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{src}: {:?}", p.defects);
    p.expr
}

/// The body's one diagnostic, asserting no defect.
fn refused(src: &str) -> String {
    let p = body(src);
    assert!(p.defects.is_empty(), "{src}: {:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{src}: {:?}", p.diags);
    p.diags[0].clone()
}

#[test]
fn a_place_is_typed_through_its_fields_and_indexes() {
    // The printer names a local by its slot and a parameter by its index.
    assert_eq!(
        clean("fn probe(f: Foe) { var r: Foe = f\n r.hp = 1 }"),
        "%0.hp: u8"
    );
    assert_eq!(clean("fn probe() { foes[2] = 1 }"), "foes[2u8]: u8");
    assert_eq!(clean("fn probe() { g = 1 }"), "g: u8");
}

#[test]
fn a_write_to_a_let_or_a_constant_is_d_let_reassigned() {
    let d = refused("fn probe() { let k: u8 = 1\n k = 2 }");
    assert!(d.starts_with("D-LET-REASSIGNED [k]"), "{d}");
    let d = refused("fn probe() { LIMIT = 2 }");
    assert!(d.starts_with("D-LET-REASSIGNED [LIMIT]"), "{d}");
}

#[test]
fn a_write_to_a_read_only_parameter_is_d_param_readonly() {
    let d = refused("fn probe(n: u8) { n = 2 }");
    assert!(d.starts_with("D-PARAM-READONLY [n]"), "{d}");
    assert!(d.contains("probe"), "{d}");
    // Through an actor reference, the write reaches the actor.
    assert_eq!(clean("proc probe(w: Walker) { w.hp = 2 }"), "?0.hp: u8");
    assert_eq!(clean("proc probe(inout n: u8) { n = 2 }"), "?0: u8");
}

#[test]
fn a_write_through_a_table_or_a_row_is_d_rom_write() {
    let d = refused("fn probe() { foe_kinds.SLIME.hp = 1 }");
    assert!(d.starts_with("D-ROM-WRITE"), "{d}");
    let d = refused("fn probe() { row.hp = 1 }");
    assert!(d.starts_with("D-ROM-WRITE"), "{d}");
}

#[test]
fn a_write_to_a_protocols_let_field_is_d_protocol_field_readonly() {
    let d = refused("proc probe(h: Hp) { h.hp = 1 }");
    assert!(d.starts_with("D-PROTOCOL-FIELD-READONLY"), "{d}");
}

#[test]
fn a_write_to_a_runtime_set_builtin_is_d_builtin_readonly() {
    let d = refused("fn probe() { ticks = 1 }");
    assert!(d.starts_with("D-BUILTIN-READONLY [ticks]"), "{d}");
}

#[test]
fn a_tests_set_is_typed_as_a_write_with_no_write_rule() {
    // 02 ▸ Tests: a test may set what a body may not.
    assert_eq!(clean("test T \"t\" {\n  set LIMIT = 3\n}"), "LIMIT: u8");
    assert_eq!(clean("test T \"t\" {\n  set g = 3\n}"), "g: u8");
}

#[test]
fn a_calls_arguments_are_in_parameter_order_with_defaults_referenced() {
    assert_eq!(
        clean("proc probe() { twice(g) }"),
        "fn twice(g, default(twice.?1)): u16"
    );
    let d = refused("proc probe() { twice(big) }");
    assert!(d.starts_with("D-NARROWING"), "{d}");
}

#[test]
fn an_inout_argument_takes_exactly_its_parameters_type() {
    assert_eq!(clean("proc probe() { bump8(&g) }"), "proc bump8(&g): ()");
    let d = refused("proc probe() { bump8(&big) }");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("argument x of bump8"), "{d}");
    assert!(d.contains("pass a place of type u8"), "{d}");
}

#[test]
fn a_ring_method_takes_the_ring_as_a_place() {
    assert_eq!(
        clean("proc probe() { q.push(3) }"),
        "ring.push(&q, 3u8): ()"
    );
    let d = refused("proc probe() { q.push(300) }");
    assert!(d.starts_with("D-LITERAL-RANGE [300]"), "{d}");
}

#[test]
fn an_owners_field_self_and_a_root_actor_field_are_names_of_the_frame() {
    let actor = |field: &str| format!("actor Probe 8x8 {{\n  hp: u8 = 3\n  {field}\n  wait 1\n}}");
    assert_eq!(clean(&actor("probe: u8 = hp")), "@hp: u8");
    assert_eq!(clean(&actor("probe: v2 = pos")), "@pos: v2");
    assert_eq!(clean(&actor("probe: Probe = self")), "self: Probe");
}
