//! Leaf `jytpVR`'s rules, each where today's checker and the elaborator
//! (shadow mode, `--features ldh-check/core-typing`) must agree: a
//! top-level constant zero divisor (rulings ▸ Fiftieth round 8), an untyped
//! fixed-point constant judged at its uses only (04:82; rulings ▸
//! Fifty-sixth round 2), exact literal shifts and a signed count beside a
//! shifted literal (04 §6 ▸ Shifts; Fifty-first round 7), a range binder's
//! type (03 ▸ Arrays), and the value of a write its place refuses.

fn codes(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

fn messages(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(codes(src), Vec::<String>::new(), "{src}");
}

// ---- A1: a typed constant zero is a zero divisor ----------------------------

#[test]
fn a_typed_integer_constant_zero_divides_by_zero() {
    assert_eq!(
        codes("let Z: u8 = 0\nproc p(w: u8) {\n  let a: u8 = w / Z\n}\n"),
        ["D-DIVIDE-BY-ZERO :3"]
    );
    assert_eq!(
        codes("let Z: u16 = 0\nproc p(w: u16) {\n  var x: u16 = w\n  x %= Z\n}\n"),
        ["D-DIVIDE-BY-ZERO :4"]
    );
}

#[test]
fn a_typed_constant_folded_to_zero_divides_by_zero() {
    assert_eq!(
        codes("let M: u8 = 255\nlet Z: u8 = M - 255\nproc p(w: u8) {\n  let a: u8 = w % Z\n}\n"),
        ["D-DIVIDE-BY-ZERO :4"]
    );
}

#[test]
fn a_typed_fixed_point_constant_zero_divides_by_zero() {
    for decl in ["let ZX: fx = 0", "let ZX: fx = 0.0"] {
        let src = format!("{decl}\nproc p(f: fx) {{\n  let c: fx = f / ZX\n}}\n");
        assert_eq!(codes(&src), ["D-DIVIDE-BY-ZERO :3"], "{decl}");
    }
}

#[test]
fn a_typed_constant_that_is_not_zero_divides_cleanly() {
    clean("let K: u8 = 3\nproc p(w: u8) {\n  let a: u8 = w / K\n}\n");
    clean("let K: fx = 0.5\nproc p(f: fx) {\n  let c: fx = f / K\n}\n");
}

// ---- A2: an untyped fixed-point constant is its value at each use ------------

#[test]
fn an_untyped_fixed_constant_past_fx_is_no_error_at_its_declaration() {
    clean("let H = 200.0\nvar r: px = H\n");
    clean("let H = -200.0\nvar r: px = H\n");
    clean("let A = 0.0\nlet C = A + 1000\nvar r: px = C\n");
}

#[test]
fn an_untyped_fixed_constant_is_refused_where_its_place_cannot_hold_it() {
    assert_eq!(
        messages("let A = 0.0\nlet C = A * 3 + 200\nvar r: fx = C\n"),
        ["D-LITERAL-RANGE C does not fit fx (max 127.996) in r"]
    );
}

#[test]
fn a_constant_folded_from_a_fixed_zero_is_a_zero_divisor() {
    let src = "let A = 0.0\nlet B = (A + 1) - 1\nvar x: fx = 1.5\nproc f() {\n  x = x / B\n}\n";
    assert_eq!(codes(src), ["D-DIVIDE-BY-ZERO :5"]);
}

// ---- A6: shifts ---------------------------------------------------------------

const SHIFTS: &str = "var g: u16 = 0\nproc p(s: i8) {\n";

#[test]
fn a_left_shift_of_two_literals_is_exact() {
    clean(&format!("{SHIFTS}  g = 0 << 70\n  g = 1 << 15\n}}\n"));
    assert_eq!(
        codes(&format!("{SHIFTS}  g = 1 << 70\n}}\n")),
        ["D-LITERAL-RANGE :3"]
    );
}

#[test]
fn a_literal_shifted_by_a_signed_count_draws_both_rules() {
    assert_eq!(
        codes(&format!("{SHIFTS}  g = 1 << s\n}}\n")),
        ["D-ANNOTATION-NEEDED :3", "D-TYPE-MISMATCH :3"]
    );
}

// ---- A8: a range binder's type -------------------------------------------------

#[test]
fn a_range_binder_of_two_literals_holds_every_value_the_range_gives() {
    let body =
        |range: &str| format!("var n: u8 = 0\nproc p() {{\n  for i in {range} {{ n = i }}\n}}\n");
    clean(&body("0..256"));
    clean(&body("1..=255"));
    assert_eq!(codes(&body("0..257")), ["D-NARROWING :3"]);
    assert_eq!(codes(&body("0..=256")), ["D-NARROWING :3"]);
}

// ---- A8: the value of a refused write still meets its place --------------------

#[test]
fn a_refused_write_still_judges_its_value_against_the_place() {
    let src = "record Foe { name: text, hp: u8 }\nvar foes: Foe[4]\nproc p(k: u8) {\n  let i: foes.Index = 0\n  i = 7\n  k = 300\n}\n";
    assert_eq!(
        codes(src),
        [
            "D-LET-REASSIGNED :5",
            "D-LITERAL-RANGE :5",
            "D-PARAM-READONLY :6",
            "D-LITERAL-RANGE :6"
        ]
    );
}
